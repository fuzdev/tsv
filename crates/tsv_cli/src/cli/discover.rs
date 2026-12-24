use std::borrow::Cow;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use tsv_discover::{
    BuildOutputHeuristic, DirIgnoreFiles, DirVerdict, classify_dir,
    prettierignore_outside_repo_warning, prettierignore_shadowed_warning, quote_path,
    should_format_file, unsupported_extension_error,
};
use tsv_ignore::{IgnoreStack, PathKind};

use crate::cli::out::path_text;
use crate::cli::pool::{Claim, ReportKey, WorkQueue, default_jobs};
use crate::cli::stack::sized_thread;

/// tsv's native ignore file, discovered hierarchically (one per directory, in a
/// repo from the repo root down, outside a repo from the filesystem root down).
const FORMATIGNORE_FILE: &str = ".formatignore";

/// Prettier's ignore file — read hierarchically **inside a git repo** (one per
/// directory, from the repo root down, like `.formatignore`) for drop-in compat,
/// and **shadowed by presence** of a *sibling* `.formatignore`: when both sit in
/// one directory the `.formatignore` is used alone for that directory, even if
/// it's present-but-unreadable (so a read error can't silently demote tsv's native
/// file to prettier's — see [`read_ignore_file`]); the shadow is flagged by a
/// heads-up ([`prettierignore_shadowed_warning`]). Never read outside a git repo —
/// there a target-root `.prettierignore` triggers a heads-up warning instead (see
/// [`prettierignore_outside_repo_warning`]).
const PRETTIERIGNORE_FILE: &str = ".prettierignore";

/// The git ignore file, discovered hierarchically (one per directory) and only
/// inside a git repo — matching git, which honors `.gitignore` only in a worktree.
const GITIGNORE_FILE: &str = ".gitignore";

/// How many threads [`discover_files`] walks with at most. Listing a directory is kernel
/// work that scales with the threads doing it, flattening out past a handful.
const MAX_WALKERS: usize = 4;

/// How many files a directory's walk finds before handing them on, so a pool starts on a
/// huge directory while it is still being graded. Small: the batch only keeps a lock
/// acquire and a condvar signal off *every* file.
const FILE_BATCH: usize = 8;

/// A walk in progress, shared by the threads doing it.
///
/// The unit of work is one directory ([`DirTask`]): listing it, grading its entries, and
/// queueing the directories to descend into, which any thread may then take. Files go to
/// the same queue, so one [`claim`](Self::claim) serves a format worker both — a file if
/// one is ready, else a directory to walk until one is. Order is recovered afterwards from
/// the sort key each file is queued with, never from the order work was done in.
pub(crate) struct Walk {
    queue: WorkQueue<DirTask>,
    /// The diagnostics of every directory finished so far, in no particular order.
    messages: Mutex<Messages>,
}

/// What a walk has to say besides the files.
#[derive(Default)]
struct Messages {
    errors: Vec<String>,
    warnings: Vec<String>,
}

impl Walk {
    pub(crate) fn new() -> Self {
        Self {
            queue: WorkQueue::new(),
            messages: Mutex::default(),
        }
    }

    /// The walk's first unit of work, held until the arguments are in the queue: it is not
    /// over while this lives, so a thread that claims early waits rather than leaving.
    pub(crate) fn begin(&self) -> Found<'_> {
        Found::of(self)
    }

    /// The next file to work on, walking directories while none is ready — `None` once
    /// the walk is over and every file is claimed. A format worker's `claim`.
    pub(crate) fn claim(&self) -> Option<(usize, PathBuf)> {
        loop {
            match self.queue.claim()? {
                Claim::File(i, path) => return Some((i, path)),
                Claim::Dir(task) => self.walk_dir(task),
            }
        }
    }

    /// Walk directories until there are none left anywhere.
    pub(crate) fn walk(&self) {
        while let Some(task) = self.queue.claim_dir() {
            self.walk_dir(task);
        }
    }

    /// The files found, in reporting order. Once the walk is over; the pool may still be
    /// working through the files.
    pub(crate) fn report_order(&self) -> Vec<ReportKey> {
        let mut keys = self.queue.take_keys();
        keys.sort_unstable();
        keys
    }

    /// The walk's diagnostics. Once it is over.
    fn diagnostics(&self, all_arguments_excluded: bool) -> Diagnostics {
        let Messages {
            mut errors,
            mut warnings,
        } = std::mem::take(&mut *self.lock_messages());
        // dedupe both channels: overlapping roots re-walk the shared subtree, so the
        // same unreadable path / pruned directory would otherwise report twice. The
        // strings are byte-identical only for the same underlying failure, so this
        // collapses duplicates without hiding a distinct one.
        errors.sort();
        errors.dedup();
        warnings.sort();
        warnings.dedup();
        Diagnostics {
            errors,
            warnings,
            all_arguments_excluded,
        }
    }

    /// Nothing under this lock can panic, so a poisoned one still holds what it held.
    fn lock_messages(&self) -> MutexGuard<'_, Messages> {
        self.messages.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One directory waiting to be walked, with everything grading its entries needs.
struct DirTask {
    /// As the root argument spelled it — the prefix of every path the walk emits, so
    /// `tsv format src` lists `src/a.ts`. A traversal error names `abs` instead.
    listed: PathBuf,
    /// Its absolute path — the one spelling its ignore files are read by and every
    /// ignore-file diagnostic names it by, whichever root or argument spelling reached
    /// it (see [`override_layer_content`]).
    abs: PathBuf,
    /// The index of the argument the walk reached it from ([`ReportKey::arg`]).
    arg: u32,
    /// Relative to the format root, `/`-joined (`""` = the format root). Child paths
    /// extend it without re-deriving from disk.
    rel: String,
    /// True only for the directory tsv was pointed at (the root of this walk), false for
    /// every descendant — gates the target-root-only `.prettierignore`-outside-a-repo
    /// warning.
    is_target_root: bool,
    /// Whether it is a git repo (`.gitignore` is read only then) and what a warning names a
    /// path by.
    format_root: Arc<FormatRoot>,
    /// The layers of every directory above this one. Shared, since few directories hold an
    /// ignore file: one that does extends its own copy for the directories below it.
    stack: Arc<IgnoreStack>,
    /// Whether the build-output heuristic is active at *this* directory's level (no
    /// `.gitignore` governs it or above). Its own `.gitignore` turns it off for its
    /// children.
    heuristic: BuildOutputHeuristic,
}

/// What one unit of the walk finds — the arguments' own, or one directory's. Dropping it
/// hands everything on and ends the unit, on an unwind too: a unit left open would park
/// every other thread for good, and `thread::scope` joins them before it resumes a panic.
pub(crate) struct Found<'w> {
    walk: &'w Walk,
    /// The index of the argument the files pushed next were reached from.
    arg: u32,
    files: Vec<PathBuf>,
    keys: Vec<ReportKey>,
    dirs: Vec<DirTask>,
    messages: Messages,
}

impl<'w> Found<'w> {
    fn of(walk: &'w Walk) -> Self {
        Self {
            walk,
            arg: 0,
            files: Vec::new(),
            keys: Vec::new(),
            dirs: Vec::new(),
            messages: Messages::default(),
        }
    }

    fn push_file(&mut self, path: PathBuf) {
        self.keys.push(ReportKey {
            path: path_sort_key(&path),
            arg: self.arg,
            index: 0,
        });
        self.files.push(path);
        if self.files.len() >= FILE_BATCH {
            self.hand_on_files();
        }
    }

    fn hand_on_files(&mut self) {
        if !self.files.is_empty() {
            self.walk.queue.push_files(&mut self.files, &mut self.keys);
        }
    }
}

impl Drop for Found<'_> {
    fn drop(&mut self) {
        self.hand_on_files();
        let Messages { errors, warnings } = &mut self.messages;
        if thread::panicking() {
            // a pool's join drops a dead worker, and what it was walking with it: the run
            // must not read as having covered that
            errors.push("panic while walking a directory (internal bug)".to_owned());
        }
        if !errors.is_empty() || !warnings.is_empty() {
            let mut all = self.walk.lock_messages();
            all.errors.append(errors);
            all.warnings.append(warnings);
        }
        self.walk.queue.finish(&mut self.dirs);
    }
}

/// The non-file half of a walk's result — reported by the caller, and sorted +
/// deduplicated (overlapping roots re-walk a shared subtree, so the same failure
/// would otherwise report twice).
pub struct Diagnostics {
    /// `path: detail` messages — reported by the caller, counted as errors.
    pub errors: Vec<String>,
    /// Non-fatal diagnostics — reported to stderr by the caller but **not**
    /// counted as errors (no effect on the exit code or stdout): the
    /// shadow warning ([`tsv_discover::shadow_warning`]), the
    /// `.prettierignore`-shadowed-by-a-sibling-`.formatignore` warning
    /// ([`prettierignore_shadowed_warning`]), the `.prettierignore`-outside-a-repo
    /// warning ([`prettierignore_outside_repo_warning`]), the excluded-argument warning
    /// for a named path an ignore file puts out of scope
    /// ([`tsv_discover::excluded_argument_warning`]), and the unreadable-ignore-file
    /// warning (a present `.gitignore`/`.formatignore`/`.prettierignore` whose read
    /// failed; see [`read_ignore_file`]).
    pub warnings: Vec<String>,
    /// Whether every argument was a named file an ignore rule excluded — what lets a caller
    /// tell such a run (not an error: a pre-commit hook with only ignored files staged)
    /// from one that found nothing.
    pub all_arguments_excluded: bool,
}

/// Result of expanding path arguments: the files to format, sorted and deduplicated,
/// plus the walk's [`Diagnostics`].
pub struct Discovered {
    pub files: Vec<PathBuf>,
    pub diagnostics: Diagnostics,
}

/// Expand files and directories into a sorted, deduplicated list of files to format.
///
/// All root arguments are validated upfront: any that don't resolve to a file or
/// directory, and any **file** argument whose extension tsv doesn't format
/// ([`unsupported_extension_error`]), fail the whole run before anything is
/// formatted (`Err` carries one message per bad argument). Traversal errors below
/// a valid root are non-fatal — collected in `Discovered::diagnostics` while the rest
/// of the tree continues.
///
/// A path an argument names is bounded by the ignore files alone: a file or directory
/// root a rule excludes — through an ancestor directory, or at itself — is skipped, with the
/// warning [`tsv_discover::excluded_argument_warning`] calls for (none for a file a
/// `.formatignore` or `.prettierignore` rule excludes), while the safety nets and the
/// build-output heuristic, which prune what a walk *discovers*, never grade one. A file
/// argument is held to its extension first: the parser dispatch behind it has no unknown
/// arm, so an unsupported extension is an argument error rather than a silent TypeScript
/// parse. A **directory** argument is a scope, not a target, so the extension check
/// doesn't apply to it — its contents are filtered by the walk. Directories recurse with
/// the extension filter. Symlinks inside directories are not followed (cycle safety) —
/// pass them explicitly to format their targets. A named symlink to a directory is walked
/// as a directory but graded by the matcher as what git grades it, a link: a
/// directory-only rule (`foo/`) does not exclude it, and one a rule does exclude counts as
/// an excluded *file* argument (`Diagnostics::all_arguments_excluded`).
///
/// # Ignore semantics (two regimes, keyed on `.git`)
///
/// For each directory root, the **format root** is the boundary the walk is
/// anchored on, resolved from the root argument (never the cwd, so a target's
/// scope is the same however its path is spelled and wherever tsv runs):
///
/// - **inside a git repo** (a `.git` ancestor exists), the format root is the
///   **repo root** — a hard stop, nothing above it is read, so `tsv format
///   --check` is reproducible across machines. Discovery honors `.gitignore`
///   hierarchically and repo-rooted like git (`git check-ignore` parity on a
///   case-sensitive filesystem); `.formatignore` and `.prettierignore` both
///   hierarchically from the repo root down (each `.prettierignore` shadowed by a
///   sibling `.formatignore`) as drop-in compat. The override files override
///   `.gitignore`.
/// - **outside a git repo**, the format root is the **filesystem root**:
///   `.gitignore` is not consulted at all (as git itself does), and
///   `.formatignore` is honored hierarchically from the filesystem root down — so
///   a `~/.formatignore` is global config for loose files. `.prettierignore` is
///   repo-only and not read here — but a `.prettierignore` in the **target root**
///   raises a non-fatal heads-up (rename it to `.formatignore`, or `git init`),
///   since prettier would have honored it
///   ([`prettierignore_outside_repo_warning`]).
///
/// Inside a repo both `.formatignore` and `.prettierignore` are hierarchical (a
/// file in any directory governs its subtree, deeper wins; a `.prettierignore` is
/// shadowed by a sibling `.formatignore`). The **safety nets**
/// (`tsv_discover::SAFETY_NET_DIRS`) are pruned wherever a walk finds them.
///
/// When a `.gitignore` governs a directory, that is the authority and the
/// `tsv_discover::HEURISTIC_DIRS` + hidden-directory **heuristic is off** — so a real source
/// `build/` (not gitignored) is formatted. Its mere *presence* is the
/// declaration: an empty or comments-only `.gitignore` still turns the heuristic
/// off (and thus formats a non-ignored `dist/`), matching git, for which an empty
/// `.gitignore` ignores nothing. With no `.gitignore` in scope the heuristic is
/// the fallback "not source" guess, except that an explicit override-layer `!`
/// re-include overrides it. Because the format root is found by
/// walking up, the repo-root ignore files apply even when tsv is invoked on a
/// subdirectory, and a subdirectory named directly is bounded by the same ignore
/// rules as when it is reached via an ancestor.
///
/// With multiple roots, overlapping spellings of the same file (`src` vs
/// `./src`, absolute vs relative, symlink aliases) are deduplicated by canonical
/// path, keeping the first spelling in sorted order — two that sort alike (`src/a.ts`,
/// `src/./a.ts`) in argument order. A single root can't produce
/// duplicates (symlinks aren't followed), and neither can roots that don't overlap —
/// so the per-file `realpath` runs only when one canonical root is an ancestor-or-self
/// of another, or a file argument is present (a file can be named twice, or sit under
/// a directory root); `tsv format src lib` pays one `realpath` per ROOT, not per file.
pub fn discover_files(paths: &[String]) -> Result<Discovered, Vec<String>> {
    discover_files_on(paths, default_jobs())
}

/// [`discover_files`] on at most `jobs` threads, for a caller told how many to use.
pub(crate) fn discover_files_on(paths: &[String], jobs: usize) -> Result<Discovered, Vec<String>> {
    let args = classify_args(paths)?;
    let walk = Walk::new();
    let excluded = seed(&args, walk.begin());
    thread::scope(|scope| {
        // file arguments alone queue no directory, and are not worth a thread
        if walk.queue.has_dirs() {
            for _ in 1..jobs.min(MAX_WALKERS) {
                // a refused thread leaves the walk to the others
                if sized_thread("tsv-walk")
                    .spawn_scoped(scope, || walk.walk())
                    .is_err()
                {
                    break;
                }
            }
        }
        walk.walk();
    });
    let order = walk.report_order();
    let diagnostics = walk.diagnostics(excluded);
    let mut found = walk.queue.into_files();
    let mut files: Vec<PathBuf> = order
        .iter()
        .map(|key| std::mem::take(&mut found[key.index as usize]))
        .collect();
    files.dedup();
    if roots_can_overlap(&args) {
        let mut seen: HashSet<PathBuf> = HashSet::with_capacity(files.len());
        files.retain(|p| seen.insert(canonicalize(p).unwrap_or_else(|_| p.clone())));
    }
    Ok(Discovered { files, diagnostics })
}

/// Whether two of `args` can yield the same file: a file argument among them (it
/// can repeat, or sit under a directory root), or one canonical directory root an
/// ancestor-or-self of another. A `canonicalize` failure after [`classify_args`]
/// read the argument is a race, and reads as "may overlap".
fn roots_can_overlap(args: &[Arg<'_>]) -> bool {
    if args.len() < 2 {
        return false;
    }
    let mut roots = Vec::with_capacity(args.len());
    for &arg in args {
        let Arg::Dir { path, .. } = arg else {
            return true;
        };
        let Ok(canonical) = canonicalize(Path::new(path)) else {
            return true;
        };
        roots.push(canonical);
    }
    roots.iter().enumerate().any(|(i, a)| {
        roots
            .iter()
            .enumerate()
            .any(|(j, b)| i != j && b.starts_with(a))
    })
}

/// Walk `paths` on this thread, with the files left for a pool to
/// [claim](Walk::claim) as they are found rather than returned as a set; `begun` is the
/// walk's [`begin`](Walk::begin), taken before that pool starts.
///
/// Same scope rules, same file set, same diagnostics as [`discover_files`] — the only
/// difference is that **nothing deduplicates the files**: `discover_files` is this plus
/// the exact-duplicate `dedup` and the canonical-path dedup that multiple roots require.
/// Returns once no directory is left, wherever it was walked.
///
/// A caller that streams therefore takes on two obligations:
/// - **report in sorted-path order anyway** (the `format` command's contract) —
///   [`Walk::report_order`] at the end, don't emit as results land;
/// - **only stream a single root.** Overlapping roots (`tsv format src src/a.ts`)
///   can yield the same file twice, and the dedup that removes it needs the whole
///   set. One root can't: symlinks aren't followed, so each entry is visited once.
pub(crate) fn discover_into(
    paths: &[String],
    walk: &Walk,
    begun: Found<'_>,
) -> Result<Diagnostics, Vec<String>> {
    let args = classify_args(paths)?;
    let excluded = seed(&args, begun);
    walk.walk();
    Ok(walk.diagnostics(excluded))
}

/// Classify each path argument with one `stat` apiece — and, for a directory, one
/// `lstat`, since whether it is a symbolic link is what the matcher grades it by — kept
/// for everything after: the walk's dispatch and [`roots_can_overlap`] read the same
/// answer rather than a second query that could disagree with it.
///
/// Both argument errors fail the run upfront, all reported, nothing written: a path
/// that resolves to neither a file nor a directory, and a **file** argument tsv
/// doesn't format. The extension check applies only to file arguments — a directory
/// is a scope, and its contents are filtered by the walk — and a file argument is held
/// to it first, before the ignore files (see `unsupported_extension_error`: the parser
/// dispatch behind it has no unknown arm, so an unsupported extension would be parsed
/// as TypeScript). `Ok` carries every argument, in order.
fn classify_args(paths: &[String]) -> Result<Vec<Arg<'_>>, Vec<String>> {
    let mut args = Vec::with_capacity(paths.len());
    let mut bad = Vec::new();
    for p in paths {
        match fs::metadata(p) {
            Ok(metadata) if metadata.is_dir() => args.push(Arg::Dir {
                path: p,
                symlink: fs::symlink_metadata(p).is_ok_and(|meta| meta.file_type().is_symlink()),
            }),
            Ok(metadata) if metadata.is_file() => match unsupported_extension_error(p) {
                Some(error) => bad.push(error),
                None => args.push(Arg::File(p)),
            },
            _ => bad.push(format!("{}: not a file or directory", quote_path(p))),
        }
    }
    if bad.is_empty() { Ok(args) } else { Err(bad) }
}

/// Put the arguments [`classify_args`] accepted into the walk — a file argument unless an
/// ignore file excludes it ([`collect_file`]), a directory as the root to descend from —
/// returning whether every one was a named file a rule excluded.
fn seed(args: &[Arg<'_>], mut out: Found<'_>) -> bool {
    // canonical cwd so it compares cleanly with canonicalized roots below; `None` when it
    // cannot be resolved (a deleted working directory), which only a relative path
    // argument, a root or a file, ever asks for
    let cwd = std::env::current_dir()
        .and_then(|cwd| canonicalize(&cwd))
        .ok();

    // every file argument is graded in one scope, moved from each one's directory to the
    // next's rather than rebuilt per directory
    let mut file_scope = FileScope::default();
    let mut excluded_files = 0;
    for (index, &arg) in (0..).zip(args) {
        out.arg = index;
        match arg {
            // the extension check is `classify_args`'s, already applied
            Arg::File(path) => {
                if collect_file(path, cwd.as_deref(), &mut file_scope, &mut out) {
                    excluded_files += 1;
                }
            }
            // a symlinked directory a rule excludes counts as a file argument would: the
            // matcher graded it as one
            Arg::Dir { path, symlink } => {
                if collect_root(Path::new(path), symlink, cwd.as_deref(), &mut out) {
                    excluded_files += 1;
                }
            }
        }
    }
    !args.is_empty() && excluded_files == args.len()
}

/// One path argument and what it resolved to, decided once by [`classify_args`].
#[derive(Clone, Copy)]
enum Arg<'a> {
    File(&'a str),
    Dir {
        path: &'a str,
        /// The argument is a symbolic link to the directory: walked as a directory, graded
        /// by the matcher as a link ([`collect_root`]).
        symlink: bool,
    },
}

/// Set up the ignore evaluation for one directory `root`, then queue it to be walked.
///
/// Resolves the **format root** — the repo root inside a git tree, else the
/// filesystem root — and preloads the [`IgnoreStack`] for the ancestors *above*
/// `root` (format root down to `root`'s parent): `.formatignore` at each level
/// (and, inside a repo, a `.prettierignore` it shadows per-directory), and
/// `.gitignore` at each level when in a repo. `root` itself, and everything below it, reads its own ignore
/// files in [`Walk::walk_dir`] from the directory listing it already fetches,
/// so an ignore-file-free subtree costs no speculative opens. The heuristic is
/// seeded off once any `.gitignore` above `root` is in scope. `root`'s display
/// spelling is preserved for the emitted paths; matching uses the
/// format-root-relative path threaded down the walk.
///
/// `symlink` says the argument is a symbolic link to the directory, which the matcher
/// grades as git grades it — a link, never a directory: `git check-ignore foo` with a
/// `foo/` rule says not ignored, since a directory-only pattern matches no link, and
/// prettier reads its ignore files the same way. So the gate asks the matcher about a
/// file at the link's path, and a warning's re-include lines name the link (`!/foo`,
/// which a `!/foo/` would not reach). Returns whether a rule excluded such a link — the
/// one directory argument counted as an excluded file argument, since it was graded as
/// one.
fn collect_root(root: &Path, symlink: bool, cwd: Option<&Path>, out: &mut Found<'_>) -> bool {
    let Some(root_abs) = absolute_named_path(root, cwd) else {
        out.messages
            .errors
            .push(tsv_discover::unresolvable_root_error(
                &root.to_string_lossy(),
            ));
        return false;
    };
    let format_root = FormatRoot::of(&root_abs);

    // `root` relative to the format root (an ancestor-or-self of `root_abs`, so
    // this never fails; `""` means `root` *is* the format root).
    let base_rel = rel_to(&format_root.path, &root_abs);

    // Preload the ancestors *above* `root` (format root → `root`'s parent). `root`
    // itself is excluded: `walk_dir` reads its ignore files from the
    // listing it fetches anyway.
    let chain = ancestor_chain(&format_root.path, &root_abs);
    let (stack, heuristic) = preload_ancestors(
        &chain[..chain.len() - 1],
        &format_root,
        &mut out.messages.warnings,
    );

    // A named root is bounded by the ignore files alone, gated here once with the full,
    // ancestor-walking matcher: a root a rule excludes — through an ancestor (`tsv format
    // build/sub` with a gitignored `build/`) or at itself — puts nothing under it in
    // scope, and the run says so. The walk's leaf-only query (`tsv_discover` calls
    // `is_ignored_leaf`) is exact only once an entry's ancestors are cleared, which holds
    // for everything the walk descends into but not for `root`, so this gate is also
    // what keeps that query sound. (The format root itself — `base_rel` empty — has no
    // ancestors and is never excluded.)
    //
    // The safety nets and the build-output heuristic grade neither the root nor its
    // ancestors, in either regime: they prune what a walk discovers, and the caller
    // named this directory — so `tsv format node_modules/pkg` or `dist/sub` walks what
    // `tsv format node_modules` or `dist` walks there. Below the root they classify every
    // child as usual.
    // the matcher's kind for the argument: a directory, unless it is a link to one
    let kind = PathKind::from_is_dir(!symlink);
    if stack.is_ignored(&base_rel, kind) {
        if let Some(warning) = tsv_discover::excluded_argument_warning(
            &root.to_string_lossy(),
            &base_rel,
            kind,
            format_root.loose_root().as_deref(),
            &stack,
        ) {
            out.messages.warnings.push(warning);
        }
        return symlink;
    }

    let arg = out.arg;
    out.dirs.push(DirTask {
        arg,
        listed: root.to_path_buf(),
        abs: root_abs,
        rel: base_rel,
        is_target_root: true,
        format_root: Arc::new(format_root),
        stack: Arc::new(stack),
        heuristic,
    });
    false
}

/// A stack loaded with the ignore layers of `dirs` — a directory root's ancestors, from
/// `format_root` down to its parent ([`collect_root`]), reading nothing inside one a rule
/// excludes ([`push_dir_layers`]), which puts the root out of scope — and whether the
/// build-output heuristic is still on below them (no `.gitignore` among them was read).
fn preload_ancestors(
    dirs: &[PathBuf],
    format_root: &FormatRoot,
    warnings: &mut Vec<String>,
) -> (IgnoreStack, BuildOutputHeuristic) {
    let mut stack = IgnoreStack::new();
    let mut heuristic = BuildOutputHeuristic::Active;
    for dir in dirs {
        if push_dir_layers(dir, format_root, &mut stack, warnings)
            .is_some_and(|pushed| pushed.gitignore)
        {
            heuristic = BuildOutputHeuristic::Inactive;
        }
    }
    (stack, heuristic)
}

/// Push the ignore layers of `dir` — a directory no listing is held for — onto `stack`,
/// anchored relative to `format_root`, or `None`, reading nothing, when a rule in the
/// layers already pushed excludes `dir`, itself or through an ancestor: the walk prunes
/// such a directory without listing
/// it, so it never reads — nor warns about — the ignore files inside, which could bring
/// nothing under the directory back in scope anyway (git's parent-directory rule). A
/// named file's quiet skip depends on it: an unreadable or symlinked file, or a shadow,
/// inside the directory that excludes the file would otherwise be the run's only output.
/// The one preload a named path gets, for a directory root's ancestors
/// ([`preload_ancestors`]) and for each directory a file argument's scope moves into
/// ([`FileScope::enter`]); `stack` must already hold what this pushed for every ancestor of
/// `dir`.
///
/// The gate is all this adds to [`push_layers`], which the descent reaches too: the
/// preload differs from a walked directory only in [probing](IgnorePresence::probe) for
/// the files a listing would have named.
fn push_dir_layers(
    dir: &Path,
    format_root: &FormatRoot,
    stack: &mut IgnoreStack,
    warnings: &mut Vec<String>,
) -> Option<PushedLayers> {
    let anchor = rel_to(&format_root.path, dir);
    if stack.is_ignored(&anchor, PathKind::Directory) {
        return None;
    }
    Some(push_layers(
        dir,
        &anchor,
        format_root.in_repo,
        IgnorePresence::probe(dir, format_root.in_repo),
        stack,
        warnings,
    ))
}

/// Which of one directory's ignore files are there — the facts [`push_layers`] decides
/// over, so the two walks learn presence their own way (a [probe](Self::probe) for a
/// directory no listing is held for, the listing itself in [`Walk::walk_dir`]) and
/// read the same files either way.
///
/// `prettierignore` is presence, not a decision to read: `override_layer_content` consults it
/// only inside a repo, and outside one it feeds the target root's heads-up
/// ([`prettierignore_outside_repo_warning`]) instead. It is also the one field a caller
/// may leave `false` unasked — see [`Self::probe`].
#[derive(Clone, Copy, Default)]
struct IgnorePresence {
    formatignore: bool,
    prettierignore: bool,
    gitignore: GitignorePresence,
}

impl IgnorePresence {
    /// Whether the directory holds any ignore file at all.
    fn any(self) -> bool {
        self.formatignore || self.prettierignore || self.gitignore != GitignorePresence::Absent
    }

    /// The presence at `dir` probed a file at a time — what a directory no listing is
    /// held for costs. `.formatignore` and `.prettierignore` take the descent's own rule
    /// ([`is_ignore_file`]), `.gitignore` git's ([`GitignorePresence::at`]).
    ///
    /// Outside a repo `.prettierignore` is left `false` unprobed: nothing reads it there
    /// but the target root's heads-up, which only the descent raises — and outside a repo
    /// the format root is the *filesystem* root, so an ancestor chain is long enough that
    /// a stat per level is worth not paying.
    fn probe(dir: &Path, in_repo: bool) -> Self {
        Self {
            formatignore: is_ignore_file(&dir.join(FORMATIGNORE_FILE)),
            prettierignore: in_repo && is_ignore_file(&dir.join(PRETTIERIGNORE_FILE)),
            gitignore: if in_repo {
                GitignorePresence::at(&dir.join(GITIGNORE_FILE))
            } else {
                GitignorePresence::Absent
            },
        }
    }
}

/// Push one directory's ignore layers onto `stack` at `anchor`, returning which it
/// pushed — the single statement of the ladder both walks run, so a preload and a
/// descent cannot drift on it.
///
/// The override layer first ([`override_layer_content`], which also warns about a
/// `.prettierignore` its sibling shadows), then the `.gitignore`, which pushes only from
/// a regular file: a symlinked one git does not follow and an unreadable one has no
/// rules to apply, so both warn and push nothing — leaving the build-output heuristic on
/// for the subtree, which the warning is what makes visible. Nothing here is gated on
/// `in_repo` beyond what `override_layer_content` gates itself: outside a repo
/// `presence.gitignore` is already [`GitignorePresence::Absent`], by the rule each caller
/// read it with.
///
/// `dir` is the directory's **absolute** path — the one spelling its ignore files are
/// read by and every ignore-file diagnostic names it by, whichever root or argument
/// spelling reached it (see [`override_layer_content`]).
fn push_layers(
    dir: &Path,
    anchor: &str,
    in_repo: bool,
    presence: IgnorePresence,
    stack: &mut IgnoreStack,
    warnings: &mut Vec<String>,
) -> PushedLayers {
    let mut pushed = PushedLayers::default();
    if let Some(layer) = override_layer_content(
        dir,
        presence.formatignore,
        presence.prettierignore,
        in_repo,
        warnings,
    ) {
        layer.push_onto(stack, anchor);
        pushed.overrides = true;
    }
    match presence.gitignore {
        GitignorePresence::Absent => {}
        GitignorePresence::Symlink => warnings.push(tsv_discover::gitignore_symlink_warning(
            &dir.join(GITIGNORE_FILE).to_string_lossy(),
        )),
        GitignorePresence::File => {
            if let Some(content) = read_ignore_file(&dir.join(GITIGNORE_FILE), warnings) {
                stack.push_gitignore(anchor, &content);
                pushed.gitignore = true;
            }
        }
    }
    pushed
}

/// Which layers one directory pushed onto a stack — what taking it back off pops.
#[derive(Clone, Copy, Default)]
struct PushedLayers {
    overrides: bool,
    gitignore: bool,
}

impl PushedLayers {
    fn pop_from(self, stack: &mut IgnoreStack) {
        if self.overrides {
            stack.pop_override();
        }
        if self.gitignore {
            stack.pop_gitignore();
        }
    }
}

/// The ignore scope file arguments are graded in: the layers from a format root down
/// through the directory the latest file argument sat in. Each argument moves it to its
/// own directory — popping back to the two directories' common ancestor and pushing
/// down — so an ignore file above many named files is read and parsed once, where a
/// scope built per directory re-read every ancestor's for each (a hook naming files
/// spread over many directories parsed the repo-root `.gitignore` once per directory) —
/// and none inside a directory a rule excludes is read at all ([`push_dir_layers`]).
#[derive(Default)]
struct FileScope {
    /// Empty until the first file argument moves the scope.
    format_root: FormatRoot,
    stack: IgnoreStack,
    /// The directories on the way to the latest file argument, format root first, with what
    /// each pushed onto `stack` — `None` for one a rule excludes and every one below it,
    /// whose ignore files are never read.
    dirs: Vec<(PathBuf, Option<PushedLayers>)>,
}

impl FileScope {
    /// Move the scope to `dir`, a file argument's canonical directory.
    fn enter(&mut self, dir: &Path, warnings: &mut Vec<String>) {
        if self.dirs.last().is_some_and(|(held, _)| held == dir) {
            return;
        }
        let format_root = FormatRoot::of(dir);
        if format_root != self.format_root {
            *self = Self {
                format_root,
                ..Self::default()
            };
        }
        let chain = ancestor_chain(&self.format_root.path, dir);
        let shared = self
            .dirs
            .iter()
            .zip(&chain)
            .take_while(|((held, _), wanted)| held == *wanted)
            .count();
        for (_, pushed) in self.dirs.drain(shared..).rev() {
            if let Some(pushed) = pushed {
                pushed.pop_from(&mut self.stack);
            }
        }
        for level in chain.into_iter().skip(shared) {
            let pushed = push_dir_layers(&level, &self.format_root, &mut self.stack, warnings);
            self.dirs.push((level, pushed));
        }
    }
}

/// One file argument: into the walk unless an ignore rule excludes it — through an
/// ancestor directory or at the file itself, as it would exclude the file from the walk
/// that reached it — in which case it is skipped, with the warning the rule's file calls
/// for ([`tsv_discover::excluded_argument_warning`], which keeps a `.formatignore` or
/// `.prettierignore` rule's skip quiet). Returns whether a rule excluded it. The safety
/// nets and the build-output heuristic never apply: they prune what a walk discovers, and
/// the caller named this file.
///
/// The scope is the file's canonical directory's, resolved as a directory root's is
/// ([`collect_root`]) and moved there from the previous file argument's ([`FileScope`]).
fn collect_file(
    path: &str,
    cwd: Option<&Path>,
    scope: &mut FileScope,
    out: &mut Found<'_>,
) -> bool {
    let file = Path::new(path);
    let Some(file_abs) = absolute_named_path(file, cwd) else {
        out.messages
            .errors
            .push(tsv_discover::unresolvable_root_error(path));
        return false;
    };
    // An absolute path to a *file* always has a parent — only the filesystem root has
    // none, and `classify_args` already answered `is_file()`. Falling back to the path
    // itself keeps the arm total the one way that still grades the file: scoping on it
    // resolves the same format root and the same `rel`, where an arm that pushed the
    // file unchecked would do the one thing this module refuses everywhere else — take
    // a named path with no format root and none of its ancestors' rules
    // (`absolute_named_path`'s `None` exists to prevent exactly that). A directory
    // probe on a file is harmless: the ignore-file stats simply fail.
    let dir_abs = file_abs.parent().unwrap_or(&file_abs);
    scope.enter(dir_abs, &mut out.messages.warnings);
    let rel = rel_to(&scope.format_root.path, &file_abs);
    if !scope.stack.is_ignored(&rel, PathKind::File) {
        out.push_file(PathBuf::from(path));
        return false;
    }
    if let Some(warning) = tsv_discover::excluded_argument_warning(
        path,
        &rel,
        PathKind::File,
        scope.format_root.loose_root().as_deref(),
        &scope.stack,
    ) {
        out.messages.warnings.push(warning);
    }
    true
}

/// The boundary a walk is anchored on — the **format root** — and which regime that
/// puts the walk in: inside a git repo the repo root (reproducible — nothing above it is
/// read), where `.gitignore` is consulted and a warning names a path relative to it;
/// outside one the filesystem root (so an ancestor `.formatignore` is honored — the
/// filesystem is the API for loose files), where `.gitignore` is not consulted and a
/// warning names a path absolutely. One value for the two facts, since the second is
/// the first's: a caller reads `in_repo` or [`Self::loose_root`] off it rather than
/// carrying the regime beside the path and keeping the two in step by hand.
#[derive(Default, PartialEq, Eq)]
struct FormatRoot {
    path: PathBuf,
    in_repo: bool,
}

impl FormatRoot {
    /// The format root above `dir`.
    fn of(dir: &Path) -> Self {
        match find_repo_root(dir) {
            Some(path) => Self {
                path,
                in_repo: true,
            },
            None => Self {
                path: filesystem_root(dir),
                in_repo: false,
            },
        }
    }

    /// The root's display path where a warning names a path absolutely — outside a git
    /// repo, where the format root is the filesystem root
    /// ([`tsv_discover::excluded_argument_warning`]'s `loose_root`) — and `None` inside
    /// one, where a path reads relative to the repo root.
    fn loose_root(&self) -> Option<Cow<'_, str>> {
        (!self.in_repo).then(|| self.path.to_string_lossy())
    }
}

/// A named path made absolute, **at the location it was typed**: its parent directory
/// canonicalized (so `..` and a linked ancestor resolve once) and its own name kept, so a
/// path that is itself a symbolic link is graded — by the ignore files, and for the format
/// root above it — where the link sits, not where it points. That is how git reads
/// `check-ignore link.ts` and prettier its ignore files: a rule naming `link.ts` excludes
/// it, and a link into a gitignored `build/` is not under `build/`. (Resolving the link
/// instead graded the target, and spelled a warning's re-include lines for a path the
/// argument never named.) The dedup across overlapping arguments still keys on the
/// canonical path, since two spellings of one file are the same file wherever either is
/// graded. A path with no name of its own (`.`, `..`, a root) canonicalizes whole.
/// Falls back to [`absolutize`] when the parent will not canonicalize; `None` is a
/// relative path with no working directory to join it onto, which the caller refuses
/// ([`tsv_discover::unresolvable_root_error`]): taken as named, it would anchor on no
/// format root and read none of its ancestors' ignore files, silently widening the scope.
fn absolute_named_path(path: &Path, cwd: Option<&Path>) -> Option<PathBuf> {
    let lexical = match (path.parent(), path.file_name()) {
        // `Path::parent` of a bare name is `""`: the working directory, canonical already
        (Some(parent), Some(name)) if parent.as_os_str().is_empty() => {
            cwd.map(|cwd| cwd.join(name))
        }
        (Some(parent), Some(name)) => canonicalize(parent).ok().map(|p| p.join(name)),
        _ => canonicalize(path).ok(),
    };
    lexical.or_else(|| absolutize(path, cwd))
}

/// `fs::canonicalize` as this module reads it: the resolved path, with the **verbatim
/// prefix** Windows returns it under (`\\?\C:\…`, `\\?\UNC\server\share\…`) taken off.
/// Left on, it reaches two places that read the path as text: every diagnostic naming a
/// path outside a repo, whose format root is the filesystem root and would print as
/// `\\?\C:\`, and [`FileScope::enter`], which compares one argument's directory against
/// the last one's — an argument [`absolutize`] had to spell (its parent would not
/// canonicalize) sits beside one that did, and the two spellings of one directory read
/// as a move to another format root, rebuilding a scope that need not move. Stripping
/// changes no file access: std re-adds the prefix itself wherever a path needs it
/// (`maybe_verbatim`, behind every fs entry point — a path past the legacy limit is
/// re-prefixed, a shorter absolute one passes to Win32 as spelled, which is the spelling
/// every walked path, joined from the argument, takes anyway; a name only a verbatim path
/// reaches, a trailing dot or space Win32 normalizes away, was never reached through the
/// walk either). A no-op wherever a canonical path begins with `/`.
fn canonicalize(path: &Path) -> std::io::Result<PathBuf> {
    fs::canonicalize(path).map(strip_verbatim_prefix)
}

/// [`canonicalize`]'s prefix strip, on the path's text: `\\?\C:\a` → `C:\a`,
/// `\\?\UNC\s\v\a` → `\\s\v\a`, anything else as it is (a verbatim prefix over
/// some other shape — a device path — keeps the spelling that names it).
///
/// `pub` for `tests/cli_tests/`, which builds an expectation from its own
/// `fs::canonicalize` and must spell the result the way the CLI prints it. Reaching the
/// rule beats re-stating it: a second spelling in the test is a second thing to keep
/// right, and the one in `tsv_discover::FORMATTABLE_EXTENSIONS` is already gated there for
/// that reason.
pub fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path;
    };
    let Some(rest) = text.strip_prefix(r"\\?\") else {
        return path;
    };
    if let Some(unc) = rest.strip_prefix(r"UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && rest.as_bytes().get(1) == Some(&b':')
    {
        PathBuf::from(rest)
    } else {
        path
    }
}

/// The override layer one directory contributes, read by the precedence the two walks
/// share: `.formatignore` whenever present (every level, in or out of a repo);
/// inside a repo, a `.prettierignore` is the drop-in fallback at every level
/// (hierarchical, like `.formatignore`), used solely when no *sibling*
/// `.formatignore` is present. Precedence is by PRESENCE, not readability — a
/// present-but-unreadable `.formatignore` still shadows: `read_ignore_file` warns
/// and yields no rules rather than silently falling through to `.prettierignore`.
///
/// A shadowed `.prettierignore` is warned about here too, at whichever directory the
/// shadow sits — the ancestor preload and the descent both reach this, so the
/// warning fires whether the shadowing directory is walked or only preloaded
/// (targeting `pkg` under a repo root holding both files warns like targeting `.`).
/// One statement of the ladder, so the two callers cannot drift on it; they differ
/// only in how presence was learned (a listing, or an [`is_ignore_file`] probe).
///
/// `dir` is the directory's **absolute** path — an ancestor as preloaded, a walked
/// directory as its [`DirTask::abs`] — never an argument spelling: the one
/// spelling its ignore files are read by and its diagnostics name it by, whichever root
/// or spelling reached it. Diagnostics dedupe by exact string ([`Walk::diagnostics`]), so a
/// directory named once as an argument and once as a preloaded ancestor
/// (`tsv format . sub`), or under two argument spellings (`tsv format . ./`), would
/// otherwise warn once per spelling.
fn override_layer_content(
    dir: &Path,
    has_formatignore: bool,
    has_prettierignore: bool,
    in_repo: bool,
    warnings: &mut Vec<String>,
) -> Option<OverrideLayer> {
    if let Some(warning) = prettierignore_shadowed_warning(
        &dir.to_string_lossy(),
        DirIgnoreFiles {
            in_repo,
            formatignore: has_formatignore,
            prettierignore: has_prettierignore,
        },
    ) {
        warnings.push(warning);
    }
    let (file, prettierignore) = if has_formatignore {
        (FORMATIGNORE_FILE, false)
    } else if in_repo && has_prettierignore {
        (PRETTIERIGNORE_FILE, true)
    } else {
        return None;
    };
    let content = read_ignore_file(&dir.join(file), warnings)?;
    Some(OverrideLayer {
        content,
        prettierignore,
    })
}

/// One directory's override layer: its content, and which of the two files it was read from —
/// the file a warning about one of its rules names.
struct OverrideLayer {
    content: String,
    prettierignore: bool,
}

impl OverrideLayer {
    /// Push the layer onto `stack` at `anchor`, as the file it was read from.
    fn push_onto(&self, stack: &mut IgnoreStack, anchor: &str) {
        if self.prettierignore {
            stack.push_prettierignore(anchor, &self.content);
        } else {
            stack.push_formatignore(anchor, &self.content);
        }
    }
}

impl Walk {
    /// List one directory, grade its entries, and hand on what they come to.
    fn walk_dir(&self, task: DirTask) {
        // held first: the task's unit of work ends when this drops, however that happens
        let mut out = Found::of(self);
        let DirTask {
            arg,
            listed,
            abs,
            rel,
            is_target_root,
            format_root,
            mut stack,
            heuristic,
        } = task;
        out.arg = arg;
        let in_repo = format_root.in_repo;
        // Materialize the listing once: it's used twice — to read THIS dir's own
        // ignore files (opening one only when the listing actually contains it, so an
        // ignore-file-free dir costs zero speculative `open`s) before classifying its
        // children, then to walk the entries. Only the name and the file type are
        // kept, not the `DirEntry`: an entry holds the directory handle open, and its name
        // is an owned `OsString` already. Paths are rebuilt with `listed.join(&name)`,
        // which is exactly what `DirEntry::path` does.
        let mut entries: Vec<(OsString, fs::FileType)> = Vec::new();
        match fs::read_dir(&listed) {
            Ok(read_dir) => {
                for entry in read_dir {
                    let entry = match entry {
                        Ok(entry) => entry,
                        Err(e) => {
                            out.messages
                                .errors
                                .push(format!("{}: read_dir entry failed: {e}", path_text(&abs)));
                            continue;
                        }
                    };
                    match entry.file_type() {
                        Ok(file_type) => entries.push((entry.file_name(), file_type)),
                        Err(e) => out.messages.errors.push(format!(
                            "{}: file_type failed: {e}",
                            path_text(&abs.join(entry.file_name()))
                        )),
                    }
                }
            }
            // named by the absolute path, as every ignore-file warning names its directory,
            // so `tsv format t ./t` reports an unreadable `t/locked` once, not once per spelling
            Err(e) => {
                out.messages
                    .errors
                    .push(format!("{}: read_dir failed: {e}", path_text(&abs)));
                return;
            }
        }

        // Single pass over the listing for the ignore-file presence flags this dir
        // needs, rather than a linear scan per name. `read_dir` order is arbitrary
        // (not sorted), so there's nothing to short-circuit on; one pass bounds the
        // cost on a large directory regardless of how many names we check.
        let mut presence = IgnorePresence::default();
        for (name, file_type) in &entries {
            let n = name.as_os_str();
            let present = if n == OsStr::new(FORMATIGNORE_FILE) {
                &mut presence.formatignore
            } else if n == OsStr::new(PRETTIERIGNORE_FILE) {
                &mut presence.prettierignore
            } else {
                if in_repo && n == OsStr::new(GITIGNORE_FILE) {
                    // git's presence rule, which the listing's unfollowed file type answers
                    presence.gitignore = GitignorePresence::of_listing(*file_type);
                }
                continue;
            };
            // the preload's presence rule (`is_ignore_file`): a listing's file type does
            // not follow a symlink, so only a link costs the `stat` that asks what it
            // points at
            *present =
                file_type.is_file() || (file_type.is_symlink() && is_ignore_file(&abs.join(n)));
        }
        // the ladder itself is `push_layers`, shared with the ancestor preload
        // (`push_dir_layers`) — this path differs only in having read presence off the
        // listing instead of probing for it
        let mut pushed = PushedLayers::default();
        if presence.any() {
            // the layers are shared, so this copies a reference to each
            let mut own = (*stack).clone();
            pushed = push_layers(
                &abs,
                &rel,
                in_repo,
                presence,
                &mut own,
                &mut out.messages.warnings,
            );
            stack = Arc::new(own);
        }
        // outside a git repo a target-root `.prettierignore` is silently skipped (tsv
        // reads `.formatignore` there) — warn, from the listing already in hand (no
        // extra stat), pointing at the rename / `git init` fixes. Bounded to the
        // target root: outside a repo tsv's regime is `.formatignore`-only at every
        // depth (the hierarchical `.prettierignore` read is repo-only), so this is a
        // courtesy heads-up at the entry point, not a per-directory scan — and a subdir
        // target has no `.git` boundary to anchor an upward walk on. The preload raises
        // it for no ancestor, which is why `IgnorePresence::probe` can leave
        // `prettierignore` unasked outside a repo where this reads it.
        if is_target_root
            && let Some(warning) = prettierignore_outside_repo_warning(
                &abs.to_string_lossy(),
                DirIgnoreFiles {
                    in_repo,
                    formatignore: presence.formatignore,
                    prettierignore: presence.prettierignore,
                },
            )
        {
            out.messages.warnings.push(warning);
        }
        // this dir's own `.gitignore`, if `push_layers` pushed one, turns the heuristic off
        // for its children — an unreadable or symlinked one pushes nothing, so the heuristic
        // stays on for the subtree and the warning it raised is what makes that visible
        let child_heuristic = if pushed.gitignore {
            BuildOutputHeuristic::Inactive
        } else {
            heuristic
        };

        for (name_os, file_type) in &entries {
            // the matcher and the extension test read the name as text, lossily for the
            // rare non-UTF-8 one — the paths the walk emits and descends into are joined
            // from the raw `OsStr` below, since a U+FFFD spelling names nothing on disk
            let name = name_os.to_string_lossy();
            // Only a directory (to classify) or a formattable file (to take a verdict)
            // needs the relative path — and on an app repo most entries are neither (the
            // lockfiles, the `.md`, the images, and any symlink, which the walk never
            // follows), so the extension is read ahead of the `String` the verdict takes.
            let wanted =
                file_type.is_dir() || (file_type.is_file() && tsv_discover::is_formattable(&name));
            if !wanted {
                continue;
            }
            let child_rel = if rel.is_empty() {
                name.to_string()
            } else {
                format!("{rel}/{name}")
            };

            if file_type.is_dir() {
                // the per-directory prune/descend decision — safety nets, the
                // build-output heuristic (+ its shadow warning), and the matcher —
                // lives in `tsv_discover` so the native CLI, the WASM CLI, and the VS
                // Code extension share one verdict. The FS walk and the layers stay here.
                match classify_dir(&child_rel, child_heuristic, &stack) {
                    DirVerdict::Prune => continue,
                    DirVerdict::PruneWithWarning => {
                        out.messages.warnings.extend(tsv_discover::shadow_warning(
                            &child_rel,
                            format_root.loose_root().as_deref(),
                            &stack,
                        ));
                        continue;
                    }
                    DirVerdict::Descend => {}
                    // `DirVerdict` is non-exhaustive, so a variant added to it lands here with no
                    // compile error (the `=` pin on tsv_discover means only a workspace edit adds
                    // one): it prunes, as cli.js prunes every tag but `descend`, since skipping a
                    // directory never rewrites a file it should not
                    _ => continue,
                }
                // the child reads its own ignore files when its turn comes. The paths are
                // built only here, so a pruned dir or a non-formatted file never pays for
                // the allocations.
                out.dirs.push(DirTask {
                    arg,
                    listed: listed.join(name_os),
                    abs: abs.join(name_os),
                    rel: child_rel,
                    is_target_root: false,
                    format_root: Arc::clone(&format_root),
                    stack: Arc::clone(&stack),
                    heuristic: child_heuristic,
                });
            } else if should_format_file(&child_rel, &stack) {
                out.push_file(listed.join(name_os));
            }
        }
    }
}

/// Whether `path` names an ignore file: a regular file, reached through a symlink
/// the way reading it is. A directory of that name holds no rules — reading it would
/// fail with `EISDIR` and warn about rules that were never there — and a dangling
/// link is absent. The one presence rule both walks apply: the ancestor preload
/// probes with it, and the descent asks it of a listing entry that is a symlink.
fn is_ignore_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// How an in-tree `.gitignore` is present — by git's rule rather than
/// [`is_ignore_file`]'s. git does not follow a symbolic link to one: it warns that it
/// cannot access the file and applies none of its rules. So a link is its own answer,
/// which the walk reports ([`tsv_discover::gitignore_symlink_warning`]) and otherwise
/// treats as a file whose rules could not be read; anything but a regular file or a link
/// is absent, as for the override layer.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum GitignorePresence {
    /// The default so [`IgnorePresence`] can start from one: a directory outside a repo
    /// never asks, and a listing that never names a `.gitignore` never sets it.
    #[default]
    Absent,
    File,
    Symlink,
}

impl GitignorePresence {
    /// The presence a directory listing's own, unfollowed, file type states.
    fn of_listing(file_type: fs::FileType) -> Self {
        if file_type.is_symlink() {
            GitignorePresence::Symlink
        } else if file_type.is_file() {
            GitignorePresence::File
        } else {
            GitignorePresence::Absent
        }
    }

    /// The presence at `path`, probed without following a link — the ancestor preload's
    /// question, asked with no listing to read it from.
    fn at(path: &Path) -> Self {
        fs::symlink_metadata(path).map_or(GitignorePresence::Absent, |metadata| {
            GitignorePresence::of_listing(metadata.file_type())
        })
    }
}

/// The nearest ancestor of `start` (inclusive) that holds a `.git` entry (dir
/// *or* file — worktrees and submodules use a `.git` file) — the repo root — or
/// `None` if there is no git tree above `start`.
fn find_repo_root(start: &Path) -> Option<PathBuf> {
    let mut cur = Some(start);
    while let Some(dir) = cur {
        if dir.join(".git").exists() {
            return Some(dir.to_path_buf());
        }
        cur = dir.parent();
    }
    None
}

/// The filesystem root above `start` (the topmost ancestor — `/` on Unix, a
/// prefix root on Windows). The format-root fallback outside a git repo, so the
/// `.formatignore` walk spans the whole path and the cwd never enters.
fn filesystem_root(start: &Path) -> PathBuf {
    start
        .ancestors()
        .last()
        .map_or_else(|| start.to_path_buf(), Path::to_path_buf)
}

/// The chain of directories from `format_root` (inclusive) down to `leaf`
/// (inclusive), shallowest first. `format_root` must be an ancestor-or-equal of
/// `leaf`.
fn ancestor_chain(format_root: &Path, leaf: &Path) -> Vec<PathBuf> {
    let mut chain = Vec::new();
    let mut cur = leaf;
    loop {
        chain.push(cur.to_path_buf());
        if cur == format_root {
            break;
        }
        match cur.parent() {
            Some(parent) => cur = parent,
            None => break,
        }
    }
    chain.reverse();
    chain
}

/// Best-effort absolute form of `path` when `fs::canonicalize` fails (e.g. a
/// permission error mid-walk) — joined onto `cwd` if relative, otherwise as-is,
/// with `.` and `..` resolved lexically. Unlike `canonicalize` it does not resolve
/// symlinks; it only feeds the format-root walk, which still lands on an
/// ancestor-or-self of `path`. The `..` resolution is not cosmetic: `rel_to` keeps
/// `Normal` components alone, so an unresolved `..` would be *deleted* from the
/// format-root-relative path rather than applied, anchoring the walk one directory
/// off.
///
/// `None` for a relative `path` with no `cwd` (the working directory could not be
/// resolved — deleted, say): there is nothing absolute to join it onto, and resolving
/// its `..` against an empty base would pop past the start and drop them.
fn absolutize(path: &Path, cwd: Option<&Path>) -> Option<PathBuf> {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd?.join(path)
    };
    let mut normalized = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other),
        }
    }
    Some(normalized)
}

/// `path` relative to `format_root` as a `/`-joined string (the anchor form the
/// `IgnoreStack` layers want). `format_root` is always an ancestor-or-equal of
/// `path`, so the `strip_prefix` never fails; `""` means `path` *is* the root.
fn rel_to(format_root: &Path, path: &Path) -> String {
    // `""` on a failed strip would read as the root itself and walk the path with none
    // of its ancestors' rules, so the invariant is asserted rather than absorbed
    debug_assert!(
        path.starts_with(format_root),
        "{} is not under its format root {}",
        path.display(),
        format_root.display()
    );
    path.strip_prefix(format_root).map_or_default(path_to_rel)
}

/// A byte key reproducing `Path`'s component-wise ordering as a plain byte
/// string, so a key built once per path replaces the O(n log n) re-parsing
/// of `PathBuf` components that dominates discovery once the matcher is optimized.
/// Each component is prefixed with a `\0` sentinel — which sorts before every real
/// filename byte — so a shorter path at a component boundary sorts first
/// (`a/y.ts` before `a-b/x.ts`), exactly like `Path::cmp` and the WASM CLI's
/// `compare_paths`. A filename contains neither the path separator nor `\0`, so
/// the sentinel is unambiguous.
pub(crate) fn path_sort_key(path: &Path) -> Vec<u8> {
    let mut key = Vec::new();
    for component in path.components() {
        key.push(0);
        key.extend_from_slice(component.as_os_str().as_encoded_bytes());
    }
    key
}

/// The path a [`path_sort_key`] was taken from, rebuilt from its components — for a
/// report slot whose `PathBuf` went with the worker that died holding it, so the report
/// can still name the file. Exact on unix, where a component is its own bytes; a lossy
/// spelling elsewhere, which a diagnostic can bear.
pub(crate) fn path_from_sort_key(key: &[u8]) -> PathBuf {
    let mut path = PathBuf::new();
    for component in key.split(|&b| b == 0).skip(1) {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            path.push(OsStr::from_bytes(component));
        }
        #[cfg(not(unix))]
        path.push(String::from_utf8_lossy(component).as_ref());
    }
    path
}

/// A relative path's `Normal` components joined with `/` (the form ignore rules
/// match against). Empty for the format root itself.
fn path_to_rel(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Read an ignore file: its content, or `None` — silently for a `NotFound` error
/// (genuinely missing, or raced away after the listing — not the user's problem), with
/// a non-fatal warning pushed to `warnings` for any other error (invalid UTF-8 —
/// `read_to_string` is strict — permissions, …: the file is there but its rules won't
/// apply, the exact silent footgun this surfaces). Precedence between a directory's override
/// files is decided by *presence* before this read, so the two `None`s need no telling
/// apart. Mirrors the JS `read_ignore_file`.
fn read_ignore_file(path: &Path, warnings: &mut Vec<String>) -> Option<String> {
    match fs::read_to_string(path) {
        Ok(content) => Some(content),
        // not there — nothing to apply, silently (genuinely absent, or deleted between
        // the directory listing and this read)
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        // present but unreadable: warned, and no rules. Which file the directory's override
        // layer is read from was decided by PRESENCE before this read
        // (`override_layer_content`), so an unreadable `.formatignore` still shadows its
        // sibling `.prettierignore` rather than falling through to it
        Err(e) => {
            warnings.push(format!(
                "could not read {} ({e}); its ignore rules are not applied",
                path_text(path)
            ));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DirTask, FormatRoot, Walk, strip_verbatim_prefix};
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::thread;
    use tsv_discover::BuildOutputHeuristic;
    use tsv_ignore::IgnoreStack;

    fn task(listed: &str) -> DirTask {
        DirTask {
            arg: 0,
            listed: PathBuf::from(listed),
            abs: PathBuf::from(listed),
            rel: String::new(),
            is_target_root: false,
            format_root: Arc::new(FormatRoot::default()),
            stack: Arc::new(IgnoreStack::new()),
            heuristic: BuildOutputHeuristic::Inactive,
        }
    }

    /// A thread that dies mid-directory ends its unit of the walk — the threads waiting on
    /// it leave — and the run says so, with what it had found kept.
    #[test]
    fn a_walk_that_unwinds_releases_the_other_threads_and_reports_itself() {
        let walk = Walk::new();
        let claimed = thread::scope(|scope| {
            let mut begun = walk.begin();
            let worker = scope.spawn(|| std::iter::from_fn(|| walk.claim()).count());
            let walker = scope.spawn(|| walk.walk());
            // parked, both: what the unwind has to wake them from
            while !walk.queue.all_parked(1, 1) {
                thread::yield_now();
            }
            let unwound = catch_unwind(AssertUnwindSafe(|| {
                begun.push_file(PathBuf::from("a.ts"));
                begun.dirs.push(task("no/such/dir"));
                let _begun = begun;
                std::panic::resume_unwind(Box::new(()));
            }));
            assert!(unwound.is_err());
            walker.join().expect("the walker leaves");
            worker.join().expect("the worker leaves")
        });
        assert_eq!(claimed, 1);
        let errors = walk.diagnostics(false).errors;
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(errors.contains(&"panic while walking a directory (internal bug)".to_owned()));
    }

    /// A unit that unwinds leaving one directory, with a walker alone parked, wakes it: the
    /// unwinding thread is not coming back for the directory.
    #[test]
    fn a_directory_an_unwinding_thread_leaves_is_walked() {
        let walk = Walk::new();
        thread::scope(|scope| {
            let mut begun = walk.begin();
            let walker = scope.spawn(|| walk.walk());
            while !walk.queue.all_parked(0, 1) {
                thread::yield_now();
            }
            let unwound = catch_unwind(AssertUnwindSafe(|| {
                begun.dirs.push(task("no/such/dir"));
                let _begun = begun;
                std::panic::resume_unwind(Box::new(()));
            }));
            assert!(unwound.is_err());
            walker.join().expect("the walker leaves");
        });
        assert_eq!(walk.diagnostics(false).errors.len(), 2);
    }

    /// Two spellings of one path report in argument order, whichever was found first.
    #[test]
    fn spellings_of_one_path_report_in_argument_order() {
        let walk = Walk::new();
        let mut begun = walk.begin();
        for (arg, path) in [(1, "src/a.ts"), (0, "src/./a.ts")] {
            begun.arg = arg;
            begun.push_file(PathBuf::from(path));
        }
        drop(begun);
        let order: Vec<u32> = walk.report_order().iter().map(|key| key.index).collect();
        assert_eq!(order, [1, 0]);
    }

    /// A directory that cannot be listed is an error and nothing more, and the last unit to
    /// end is what ends the walk.
    #[test]
    fn the_walk_is_over_once_every_unit_has_ended() {
        let walk = Walk::new();
        let mut begun = walk.begin();
        begun.dirs.push(task("no/such/dir"));
        assert!(!walk.queue.has_dirs(), "held until the unit ends");
        drop(begun);
        assert!(walk.queue.has_dirs());
        assert!(walk.claim().is_none());
        walk.walk();
        assert_eq!(walk.diagnostics(false).errors.len(), 1);
    }

    /// The strip is a text rule, so it grades on any host: what Windows' `canonicalize`
    /// returns loses its `\\?\` prefix, and every other spelling is left alone.
    #[test]
    fn strip_verbatim_prefix_takes_off_what_windows_canonicalize_adds() {
        let strip = |text: &str| strip_verbatim_prefix(PathBuf::from(text));
        assert_eq!(strip(r"\\?\C:\repo\src"), PathBuf::from(r"C:\repo\src"));
        assert_eq!(strip(r"\\?\C:\"), PathBuf::from(r"C:\"));
        assert_eq!(
            strip(r"\\?\UNC\server\share\src"),
            PathBuf::from(r"\\server\share\src")
        );
        // a device path keeps the spelling that names it; a plain path is untouched
        for untouched in [
            r"\\?\pipe\x",
            r"C:\repo\src",
            "/home/u/src",
            r"\\server\share",
        ] {
            assert_eq!(strip(untouched), PathBuf::from(untouched), "{untouched}");
        }
    }
}
