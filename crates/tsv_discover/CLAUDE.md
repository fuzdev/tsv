# tsv_discover

> tsv's file-discovery **policy** — pure verdict functions over a `tsv_ignore`
> matcher. Zero external deps.

The single home of the decisions `tsv format`'s directory walk makes:

- the always-pruned safety nets, the build-output heuristic, and the
  formattable-extension check
- the warnings: heuristic-shadow, `.prettierignore`-shadowed,
  `.prettierignore`-outside-a-repo, symlinked-`.gitignore`, and the gate on a path
  an argument names (`excluded_argument_warning`)
- the unresolvable-root error
- the quoting every printed path takes (`quote_path`)

The three discovery surfaces — the native CLI (`tsv_cli`), the JS CLI
(`crates/tsv_wasm/npm/cli.js`, also `@fuzdev/tsv`'s fallback), and the VS Code extension — call into it instead of
reimplementing the decision, so they agree **by construction** rather than by
hand-mirrored constants and templates (the drift here caused real extension bugs).

**No public API.** Published only because `tsv_cli` (a published crate) depends on it; it
exists for tsv's own tools (`tsv_cli`, `tsv_wasm`, `tsv_napi`). Every public item is
`#[doc(hidden)]` (the re-exports in `lib.rs`, as `tsv_cli`'s lib modules are), so none of its
signatures is semver-graded and any may change in any release. No public doc (rustdoc,
README) may link one of its items — a hidden link renders dead, which `docs:audit:docsrs`
fails.

## Architecture Position

Depends only on [`tsv_ignore`](../tsv_ignore/CLAUDE.md) (the matcher) — **no other
`tsv_*` crates, no external crates**. Same zero-dep discipline as `tsv_ignore`:
keeps the format-only WASM artifact (`@fuzdev/tsv-format-wasm`) tiny and sidesteps
the dependency-approval gate.

**Policy vs. matcher.** `tsv_ignore` stays a pure gitignore(5) matcher and must
**not** absorb tsv discovery policy — the `dist`/`build`/`target` list, the
hidden-dir rule, the safety nets, the warning text all live **here**. The split:
`tsv_ignore` answers "does *this rule set* ignore this path"; `tsv_discover`
answers "should the *tsv walk* prune/descend/format this entry", which layers the
heuristic and safety nets on top of the matcher.

**Three modules, one crate root.** `lib.rs` re-exports the whole public surface from
`policy.rs` (the safety nets, the heuristic, the extension set and the verdicts over them
— `classify_dir`, `should_format_file`, `is_path_pruned`), `quote.rs` (how a printed path
is spelled, and which characters an offered ignore-file line can spell at all) and
`warnings.rs` (the diagnostics discovery raises, with the re-include ladders both
warnings offer — all but `path_shadow_warning`, the per-file replay of the shadow
warning, which sits beside `is_path_pruned` in `policy.rs`); each module carries its own
tests (`policy.rs`' and `warnings.rs`' over the shared stacks in `test_support`).

**Pure, not FS-bound.** Everything here is a decision over already-resolved
inputs (the entry name, the format-root-relative path, whether the heuristic is
active at this level, and a built `IgnoreStack`). It touches no filesystem.
Reading directories, reading ignore files, finding the repo/format root, and the
recursion driver stay in each caller — that's why the same verdict works across
the WASM boundary, where disk access is impossible.

**This is file *scope*, not language dispatch.** tsv's "Closed Scope, Open
Convention" forbids a central `Language` trait / registry / dyn dispatch. This
crate adds none — it is the policy half of the one sanctioned *scope* carve-out
(which files get reformatted). See
[docs/architecture.md §Closed Scope, Open Convention](../../docs/architecture.md#closed-scope-open-convention).

## API (hidden)

The full discovery vocabulary is reachable from the crate root, every re-export
`#[doc(hidden)]` — usually consumed via the verdicts, the pieces exposed for tsv's
own surfaces (the CLI, the WASM and N-API bindings):

- `SAFETY_NET_DIRS` / `HEURISTIC_DIRS` / `FORMATTABLE_EXTENSIONS` — the three
  name/extension-set constants.
- `is_formattable(name)` — extension check over the JS/TS family
  (`.ts`/`.mts`/`.cts`/`.js`/`.mjs`/`.cjs`, all parsed as TypeScript), `.svelte`,
  and `.css` (matches `Path::extension`; a bare `.ts` dotfile is a stem, not
  formattable), read without regard to ASCII case (`A.TS`), as prettier infers a
  parser from the lowercased name — every extension dispatch in both CLIs reads it the
  same way. `.jsx`/`.tsx` are absent — JSX is out of scope. Accepts a bare
  name or a whole path.
- `unsupported_extension_error(path) -> Option<String>` — the argument error for
  an explicitly named **file** whose extension tsv doesn't format, `None`
  otherwise — asked of a file argument first, because the parser dispatch behind a
  path has no unknown arm (everything that isn't
  `.svelte` or `.css` goes to the TypeScript parser), so an unsupported extension
  would be parsed as TypeScript — usually a baffling syntax error, and for a
  top-level-array `.json` a *successful* rewrite into invalid JSON. Prettier draws
  the same line ("No parser could be inferred"). The message's extension list
  renders from `FORMATTABLE_EXTENSIONS`, so a new language flows through; the text
  is produced once here, like `shadow_warning`.
- `unstrippable_extension_error(path) -> Option<String>` (over the crate-private `STRIPPABLE_EXTENSIONS`) — the
  extensions `tsv strip` takes (the TypeScript extensions alone; a `.svelte.ts` and a `.d.ts`
  are `.ts`) and the argument error for a file named to it outside them (read without regard
  to ASCII case, as `is_formattable` reads one) — a JavaScript file's saying why, since it
  would otherwise be read as TypeScript, where `a < b > (c)` is a generic call. A
  file-*argument* check, not discovery (the strip takes one input and walks nothing);
  `cli.js` restates the text by hand, pinned by the strip CLI rows both bins run.
- `formattable_extension_list(separator)` — the extension set rendered as prose
  (`".ts, .mts, …"`), the one spelling behind every message that lists it (the
  refusal above, the CLI's nothing-in-scope error).
- `quote_path(path) -> Cow<str>` / `quote_path_owned(path: String) -> String` /
  `quote_path_bytes(bytes) -> Cow<[u8]>` — a path as
  a diagnostic or a listing spells it: verbatim, unless it holds a control character
  (U+0000–U+001F, U+007F) or a double quote, in which case the whole path is wrapped in
  double quotes and C-escaped the way `git ls-files` prints such a name under
  `core.quotePath=false` (`\a` `\b` `\t` `\n` `\v` `\f` `\r` `\"` `\\` by name, any
  other control character as three octal digits, every other byte as itself — a byte
  outside ASCII stays raw even inside the quotes). A backslash escapes inside a quoted
  path but never triggers the quoting, since every Windows path holds one. The owned
  form hands a `String` back untouched when nothing in it needs quoting, for a caller that
  already built the text (the CLI's `error:` lines). Every
  warning and error this crate builds spells its paths through it (the re-include
  *patterns* a warning offers stay literal — they are pasted into an ignore file, which
  reads no escapes — so one that would hold a control character other than a tab is not
  offered at all, `line_can_spell`), and the CLIs route the paths they name themselves
  through the same rule (`tsv_cli::cli::out::path_bytes` / `path_text`; `cli.js` restates
  it by hand). The byte form is what a unix listing names a non-UTF-8 file by; only ASCII
  is ever rewritten, so the `str` form is the byte form on UTF-8. Spellings pinned
  against git 2.47's own output. Rationale: [`docs/cli.md`](../../docs/cli.md)
  §Multi-File Formatting, "A path holding a control character or a double quote".
- `is_safety_net(name)` — whether a directory name is an always-pruned safety net.
  A **complete, context-free** decision (safety nets prune in every mode, no
  override), so a caller walking its own tree can short-circuit before building an
  `IgnoreStack`. The build-output heuristic has **no** standalone predicate by
  design — it's contextual (needs the stack + a `BuildOutputHeuristic`), so `classify_dir`
  is its only entry point.
- `classify_dir(child_rel, BuildOutputHeuristic, &IgnoreStack) -> DirVerdict`
  — `BuildOutputHeuristic { Active, Inactive }` is `Active` while no `.gitignore` governs
  the level (`from_active(bool)` for a flag-carrying boundary — the bindings keep their JS
  `heuristic_active: boolean` and convert)
  — the per-directory decision: safety-net prune → heuristic prune (with the
  shadow-warning sub-case) → matcher prune → descend.
- `should_format_file(child_rel, &IgnoreStack) -> bool` — the per-file
  decision (`is_formattable && !ignored`). Both read the entry's name off `child_rel`'s
  last `/` segment (`child_rel` is `/`-separated and format-root-relative; a `\` is no
  separator), so there is no name argument to disagree with the path.

  Both the matcher prune and the file check use the leaf-only
  `IgnoreStack::is_ignored_leaf` (not the ancestor-walking `is_ignored`): discovery
  only reaches an entry whose ancestor directories are already cleared, so the
  re-walk is redundant — dropping it roughly halves the matcher's self-time, which
  dominates discovery on deep trees. **This relies on the caller gating the
  initial `root` with the full ancestor-walking answer** (a directory under an
  ignored ancestor, e.g. `tsv format build/sub` with a gitignored `build/`, isn't
  walk-cleared) — `tsv_cli`'s `collect_root` and `cli.js`'s do exactly that, through
  `IgnoreStack::is_ignored`. See
  `is_ignored_leaf`'s contract in [`tsv_ignore`](../tsv_ignore/CLAUDE.md).
- `is_path_pruned(rel, &IgnoreStack) -> bool` — the per-file companion to
  `classify_dir` for a consumer with **no top-down traversal** (the VS Code
  extension formats one open document at a time, so it can't thread
  a `BuildOutputHeuristic` down a walk). Given the matcher assembled from `rel`'s full
  ancestor chain, it walks the ancestor directories itself and reconstructs each
  level's `BuildOutputHeuristic` from the stack's own `.gitignore` anchors
  (`IgnoreStack::has_gitignore_above`) — off at a level once a `.gitignore` anchored
  above it is present — returning `true` at the first ancestor `classify_dir` would
  not descend into. It runs the decision through a private assert-free
  `classify_dir` half: the full-stack assembly can't satisfy the incremental walk's
  `Active ⟹ no .gitignore layer` invariant, yet stays faithful because the
  matcher's per-level query ignores layers anchored below the queried directory (a
  deeper layer fails to `relativize`), as does the `negation_under` query picking
  `Prune` vs `PruneWithWarning`, which reads only layers anchored above the directory.
  Pair with `IgnoreStack::is_ignored(rel, PathKind::File)` for the file-level match.
  `classify_dir` stays the primitive for real traversers, which thread
  the heuristic naturally as they descend. The CLIs never ask it of a path an
  argument named: see `excluded_argument_warning`.
- `path_shadow_warning(rel, loose_root, &IgnoreStack) -> Option<String>` —
  the same replay's warning: `shadow_warning` for the first ancestor
  `is_path_pruned` stops at, when that directory's verdict is `PruneWithWarning`; `None`
  otherwise. It reads the verdict rather than asking `shadow_warning` directly so a
  safety-net prune stays silent as it does on a walk, and asks only the first pruned
  ancestor, since the walk stops there. This is how a consumer with no walk names a
  `!dist/keep.ts` a prune makes a no-op, instead of skipping the file silently. Both
  `is_path_pruned` and this run one private replay (`first_pruned_ancestor`).
- `excluded_argument_warning(display, rel, kind: PathKind, loose_root, &IgnoreStack)
  -> Option<String>` — the warning for a path an argument **named** (a file, or a
  directory root) that an ignore file puts out of scope. `kind` is the kind as the
  matcher reads it, so a symbolic link is never a `PathKind::Directory` whatever it points at: a
  directory-only rule does not match a link for git, and the lines offered re-include
  the link itself (`!/foo`, which a `!/foo/` would not).

  Whether it IS out of scope is
  the matcher's answer alone (`IgnoreStack::is_ignored`), which both CLIs gate every
  named path on (`collect_root`, `collect_file`) — also what keeps the walk's leaf-only
  matcher query sound for the root: the safety nets and the build-output heuristic
  prune what a walk *discovers*, so they grade neither a named path nor its ancestors,
  while an ignore rule bounds a named path through any ancestor or at itself, exactly
  as it bounds the walk.

  This function decides only whether saying so helps: `None` when no rule excludes the path, and for a named **file** a `.formatignore`/`.prettierignore` rule
  excludes, whether or not a `.gitignore` does too — skipped quietly, as prettier skips
  it, since a pre-commit hook would otherwise warn about such a file on every commit that
  stages it.

  Every other exclusion warns, naming the file the rule sits in
  (`IgnoreStack::exclusion`'s `IgnoreSource` and `anchor_depth`). An override rule that
  bounds the path is the one named (`IgnoreStack::override_exclusion`, preferred over the
  whole stack's witness), since re-including past a `.gitignore` would leave it standing
  — and, added to the same file, override it; an override rule excluding a directory is the
  user's to narrow. When a `.gitignore` excludes an ancestor *above* the directory the
  override rule excludes, the override rule is not what bounds the path (narrowing it leaves the
  ancestor excluded, and every `!` under an excluded directory is inert), so the
  `.gitignore` exclusion is named and undone and the override rule is named after it —
  overridden by those lines when it sits in the root's own override file (a later line wins
  there), the second blocker to narrow when it sits in a deeper one — one warning naming
  both, never a second warning after the first remedy.

  A path only a `.gitignore` excludes gets the anchored lines that re-include it and nothing beside it (`!/build/`, `/build/*`, `!/build/a.ts`), every
  path spelled literally (`pattern_path` escapes `*`, `?`, `[`, `]`, `\` and trailing
  spaces, so a `[slug]` directory is no character class), for the file the repo root
  reads (`IgnoreStack::override_layer_source` — its `.prettierignore` where it has no
  `.formatignore`, since creating one would shadow it). A path holding a control
  character other than a tab — a line feed, which splits any line; a file name ending in
  `\r`, which a line's end strips; any other, which an ignore file could hold only raw and
  a warning will not print — gets no lines (`reinclude_lines` declines it, by
  `line_can_spell`) and is told to narrow the rule instead; a tab is spelled raw, as both
  CLIs pin.

  The callers' stack stops at a
  directory a rule excludes, as the walk reads no ignore file inside one, so a rule in
  such a file can still exclude the path once the directory is re-included.
  `loose_root` is the format root's display path outside a repo, where paths are named
  absolutely; inside one (`None`) they read relative to the repo root.
- `DirVerdict { Descend, Prune, PruneWithWarning }` (`Copy`; `#[non_exhaustive]`, so a
  caller's `match` carries a wildcard arm; the CLI's prunes) — on `PruneWithWarning` the
  caller fetches the text from `shadow_warning`, which takes display context
  (`loose_root`) the per-directory verdict has no other use for — the same fetch
  `npm/cli.js` makes across the binding boundary (which can't carry a tagged-union
  payload as one primitive — see below).
- `shadow_warning(dir, loose_root, &IgnoreStack) -> Option<String>` — the
  warning when a pruned directory has an override-layer `!` re-include written under it;
  `None` when none is (`IgnoreStack::negation_under`, the query behind
  `PruneWithWarning`).

  The text says what pruned it — the build-output heuristic, or an
  ignore rule and its file (`IgnoreStack::exclusion`) — names the file holding the
  re-include (the deepest, whose rules are read last) and spells, for that file, the
  lines that reach what the rules named (`shadow_reinclude_lines`): from the pruned
  directory down to the deepest directory in each rule's literal path, each re-included
  then its contents excluded again, parents first, then every rule's own pattern
  anchored — `!/dist/`, `/dist/*`, `!/dist/keep.ts` in `pkg/.formatignore` for a pruned
  `pkg/dist` under `!dist/keep.ts`, with `!/dist/sub/`, `/dist/sub/*` between for
  `!dist/sub/keep.ts` (a `/dist/*` alone would close `dist/sub` again; nothing pins a
  direct child only).

  Every re-include under the directory is re-spelled, from every
  file above it (a shallower file's relative to the named one), because the `/dist/*`
  line silences each one it does not re-spell after it. A rule reaching below its
  deepest literal directory (`!dist/**/keep.ts`, `!dist/*/keep.ts`) opens that subtree
  with git's every-directory-no-file idiom instead — `/dist/**` then `!/dist/**/` —
  since a `/dist/*` would close the directories it reaches into. A directory a rule
  re-includes **whole** (a directory-only `!dist/sub/`) takes no close at all — nothing
  under it is excluded again, no pair is spelled below it, and under a `/dist/**` an
  every-depth sibling put above it, its files come back with `!/dist/sub/**` — since a
  second rule under the same pruned directory otherwise closed what the first had
  re-included, silently, with the warning gone (pinned as a property over every
  combination of up to three rule shapes — every target readmitted, nothing unnamed
  admitted, no ladder line redundant — not as transcripts).

  The lines are anchored and relative to the file's directory, because a root-relative line does nothing in a nested file,
  and outside a repo (format root = filesystem root) in any file, while an unanchored
  one-segment `!dist/` re-includes a `dist` at every depth. An override layer is read after
  every `.gitignore` and a later line wins within a file, so the lines override the
  excluding rule wherever it sits — except an override rule in a file deeper than the
  re-include's, which is read after it: then the text says to narrow or negate that
  rule instead, adding the lines beside it where a `.gitignore` rule stands behind it
  (`IgnoreStack::gitignore_exclusion`), which narrowing alone would leave in force.

  A re-include no line can spell — its pattern ends in a carriage return, or its pattern or
  literal path holds any other control character but a tab (`line_can_spell`) — gets the
  directory escape alone, and a pruned directory whose own name holds one gets no line at
  all. `loose_root` is `excluded_argument_warning`'s. Produced
  once here; both bindings fetch it directly.
- `gitignore_symlink_warning(path) -> String` — the warning for an in-tree `.gitignore`
  that is a symbolic link: git never reads one in a working tree (gitignore(5)), so its
  rules are dropped and the build-output heuristic stays on for its subtree, which only
  the warning makes visible. `.formatignore`/`.prettierignore` keep reading through
  links, as prettier does.
- `unresolvable_root_error(root) -> String` — the traversal error for a relative
  directory root that cannot be made absolute because the working directory itself is
  gone: walked anyway it would anchor on no format root and read no ancestor's ignore
  files, silently widening the scope, so the walk refuses it.
- `prettierignore_outside_repo_warning(dir, DirIgnoreFiles) -> Option<String>` (`DirIgnoreFiles
  { in_repo, formatignore, prettierignore }`, a `Copy` struct of named presence flags, so a
  call site cannot transpose two bools; the bindings keep their JS positional booleans and
  build it at the boundary) — the heads-up when, **outside a git
  repo**, a `.prettierignore` sits in the **target root** with no sibling
  `.formatignore` shadowing it. tsv reads `.formatignore` (not `.prettierignore`)
  outside a repo, so prettier would have honored a file tsv silently skips; the
  message points at the rename / `git init` fixes. Returns `None` otherwise. The
  caller gates on *position* (only the target root — a nested or ancestor
  `.prettierignore` is not this case) and passes the presence flags it already
  read from the directory listing, so the check costs no extra filesystem access.
  Decision and text both live here, keeping the native CLI and WASM binding in
  lockstep.
- `prettierignore_shadowed_warning(dir, DirIgnoreFiles) -> Option<String>` — the heads-up when, **inside a git repo**,
  a directory holds both a `.formatignore` and a `.prettierignore`: the sibling
  `.formatignore` shadows the `.prettierignore` (one override layer per directory), so
  its rules go unread there — the drop-in counterpart to Prettier, which applies
  *both* files. The message points at merging the patterns into `.formatignore`.
  Unlike `prettierignore_outside_repo_warning` (target-root only), this fires at
  **every** directory whose override layer is read — each one the walk lists, each
  preloaded ancestor of a directory argument, each directory a file argument's scope
  enters (`tsv_cli` raises it in `override_layer_content`, via `push_layers`) — a shadow
  is per-directory. Presence-only,
  from the flags the caller already holds; same arguments and single-source
  text discipline.

## Consumers

- **`tsv_cli`** (`cli/discover.rs`) — the FS walk, format-root resolution, and
  ignore-file reading stay there; the decisions come from here:
  - the upfront argument validation both entry points share (`classify_args`): `unsupported_extension_error`
    rejects a named file tsv doesn't format (alongside the not-a-file-or-directory
    check, so the run fails before anything is written).
  - `collect_recursive`: matches `classify_dir`'s `DirVerdict` and, on
    `PruneWithWarning`, pushes `shadow_warning`'s text into the
    `Diagnostics::warnings` channel; uses `should_format_file` for the file branch;
    at the target root only, pushes any `prettierignore_outside_repo_warning` into
    the same channel.
  - `push_layers` (the layer ladder the descent and a named path's ancestors share)
    pushes any `prettierignore_shadowed_warning` and `gitignore_symlink_warning`.
  - `collect_root` / `collect_file` gate a named path with `IgnoreStack::is_ignored`
    (`excluded_argument_warning` for one a rule excludes), and refuse an unresolvable
    one with `unresolvable_root_error`.
  - Outside `cli/discover.rs`: `unstrippable_extension_error` (`commands/strip.rs`),
    `formattable_extension_list` (`commands/format.rs`), `unsupported_extension_error`
    (`cli/input.rs`).
  - Every path it names itself — the `--list`/changed-path lines
    (`cli::out::path_bytes`), its `error:` lines, traversal errors, ignore-file
    warnings and bad-argument errors (`path_text`) — is spelled by `quote_path`.
- **`tsv_wasm`** (and **`tsv_napi`**, whose `format`-gated `#[napi]` wrapper is a
  method-for-method twin) — the `format`-gated `IgnoreStack` wrapper exposes:
  - `classify_dir(child_rel, heuristic_active) -> string`
    (`"descend"|"prune"|"prune_warn"`)
  - `should_format_file(child_rel) -> bool`, `is_path_pruned(rel) -> bool`
  - returning `string | undefined`: `path_shadow_warning(rel, loose_root?)`,
    `excluded_argument_warning(display, rel, is_dir, loose_root?)` (the wrapper converts
    `is_dir` to the `PathKind` the Rust fn takes),
    `shadow_warning(dir, loose_root?)`, `unsupported_extension_error(path)`, and the
    sibling pair `prettierignore_outside_repo_warning(dir, in_repo, has_prettierignore, has_formatignore)`
    / `prettierignore_shadowed_warning(…)` (same arguments)
  - `gitignore_symlink_warning(path) -> string`, `unresolvable_root_error(root) -> string`

  The string-tag encoding
  (rather than a wasm-bindgen enum or a returned struct) needs no
  `patch_npm_package.ts` change and allocates no JS class on the common
  descend path; the `prune_warn` arm fetches the text via the separate method.
  `npm/cli.js` does a real walk, so it calls the per-directory `classify_dir` /
  `should_format_file` and every warning producer above (`shadow_warning`,
  both `.prettierignore` ones, `gitignore_symlink_warning`,
  `excluded_argument_warning`), plus the per-argument `unsupported_extension_error`
  and `unresolvable_root_error` (through a throwaway stack — the receiver is unused, an argument check running
  before any matcher exists), and keeps no policy *decision* of its own (the literal extension list does appear in its help/error text, hand-mirrored from the native CLI — the decision stays here). `quote_path` is the one text rule it restates by hand (its own `quote_path`), for the paths it names itself — the `--list`/changed-path lines, `error:` lines, its traversal and argument errors — since the binding's warnings arrive quoted already.
- **VS Code extension** (`vscode-extension-tsv-format`) — assembles an
  `IgnoreStack` per open document and calls `is_ignored(rel, false) ||
  is_path_pruned(rel)`, plus `path_shadow_warning`, `gitignore_symlink_warning` and
  both `.prettierignore` warnings for its hints. With no directory walk, `is_path_pruned` is its entry
  to the shared prune policy — it never reconstructs the heuristic walk in TS.
- **`tsv_debug`** — reuses `is_formattable`, `is_safety_net` (`SAFETY_NET_DIRS` in its tests),
  `HEURISTIC_DIRS` and `formattable_extension_list` in its audit seed resolution and corpus walkers
  (`profile.rs`; `conformance_audit`'s Markdown-link walk takes `is_safety_net` too), so the audits scan exactly the file set the formatter would.

## Behavior is pinned, not asserted

The shared discovery-parity table
(`../../tests/discovery/scenarios.json`) runs through every walker
(`../../tests/discovery_parity.rs` native; `scripts/discovery_parity_suite.ts` drives
cli.js over the WASM and N-API bindings for `test_npm.ts` /
`test_napi_npm.ts`), the matcher is
pinned against real `git check-ignore` (`tsv_ignore`'s `git_oracle`), and the
heuristic-shadow CLI tests cover the warning — so a regression fails a pinned
test, it isn't merely hoped against. The unit tests here additionally cover each
verdict branch in isolation.

Single-sourcing the *decision* only bounds drift to the **call sites**, so those
are pinned in the same table: a case carries either `expected` (the in-scope set)
or `error` (a substring of an argument error that must fail the run upfront), which
is what holds both CLIs to rejecting a named unsupported file *and* to leaving a
directory argument alone. The per-surface tests beside it pin the *write*
consequence the `--list`-based table can't see — that a rejected argument leaves
its file byte-identical, and that a directory run still formats its supported
files while skipping the rest.
