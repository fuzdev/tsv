//! Differential conformance: [`IgnoreStack`] vs real `git check-ignore`.
//!
//! The unit tests in `src/lib.rs` hard-code their git expectations ("pinned out
//! of band"); this suite instead builds the same nested-`.gitignore` trees on
//! disk in a throwaway git repo and asserts our matcher agrees with git itself,
//! candidate by candidate — so the git-faithfulness claim is checked, not
//! asserted. Requires a `git` binary: a host without one FAILS the suite rather
//! than passing it empty (seven green tests that graded nothing, in no time, is
//! how the one executable proof of parity evaporates unnoticed when a CI image
//! changes) — `TSV_GIT_ORACLE_SKIP=1` is the explicit opt-out for such a host. git runs
//! with `core.excludesFile=/dev/null` so no machine-global ignore interferes;
//! parity holds on case-sensitive filesystems and for ASCII names (the crate docs'
//! §Differences from git), so the candidates stay ASCII.

// Test harness: unwrap/expect/panic on setup or oracle failure is the desired
// behavior (a broken fixture or unusable git should fail loudly), matching the
// crate's other test modules.
#![expect(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use tsv_ignore::{IgnoreStack, PathKind};

/// Whether a `git` binary is callable.
fn git_available() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Whether the suite may skip on a host with no `git`: only when asked to, by
/// `TSV_GIT_ORACLE_SKIP=1`. Absent that, a missing oracle fails the test — a pass that
/// graded no candidate is indistinguishable from a real one in `cargo test`'s output.
fn skip_without_git_allowed() -> bool {
    std::env::var_os("TSV_GIT_ORACLE_SKIP").is_some_and(|v| v == "1")
}

/// `git check-ignore`: exit 0 => ignored, 1 => not ignored.
fn git_ignored(repo: &Path, path: &str) -> bool {
    let out = Command::new("git")
        .args(["check-ignore", "-q", "--no-index", path])
        .current_dir(repo)
        .output()
        .expect("run git check-ignore");
    match out.status.code() {
        Some(0) => true,
        Some(1) => false,
        other => panic!("git check-ignore unexpected exit {other:?} for {path}"),
    }
}

/// The Win32 device stems no file may be named after, whatever its extension
/// (`nul.ts` opens the null device rather than creating a file).
const WINDOWS_RESERVED_STEMS: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Whether Win32 can hold a file under this `/`-separated name: no component may carry a
/// `\` (a separator there, not a name byte), one of the reserved characters `<>:"|?*`, a
/// control character, a trailing space or dot, or a [reserved device
/// stem](WINDOWS_RESERVED_STEMS).
fn windows_representable(path: &str) -> bool {
    path.split('/').all(|component| {
        !component.is_empty()
            && !component.ends_with(' ')
            && !component.ends_with('.')
            && !component.contains(['\\', '<', '>', ':', '"', '|', '?', '*'])
            && !component.chars().any(|c| (c as u32) < 0x20)
            && !WINDOWS_RESERVED_STEMS.contains(
                &component
                    .split('.')
                    .next()
                    .unwrap_or(component)
                    .to_ascii_lowercase()
                    .as_str(),
            )
    })
}

/// Whether a candidate grades on the host running the suite — everywhere but Windows,
/// every one does.
///
/// The oracle materializes each candidate so directory-ness is real and `git
/// check-ignore` answers about the same path the matcher is asked about. A name Win32
/// cannot represent breaks that pairing twice over: the file cannot be created at all
/// (`bar\` is a directory path, `a*b.ts` an invalid name), and git-for-Windows reads the
/// `\` in a name like `c5\.ts` as a separator, so it answers about `c5/.ts` while the
/// matcher — pure `&str` logic over posix paths — answers about the one-component name.
/// A mismatch there would report a platform fact, not a matcher bug. Eight of the
/// suite's candidates are skipped this way; every one still grades on the linux and macOS
/// legs, where the matcher's behavior is identical because nothing in it reads the host.
fn grades_here(path: &str) -> bool {
    !cfg!(windows) || windows_representable(path)
}

/// A unique temp repo path (no temp-dir dependency).
fn fresh_repo(tag: &str) -> std::path::PathBuf {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("tsv_git_oracle_{tag}_{}_{n}", std::process::id()))
}

/// Build a git repo with the given `.gitignore` layers, materialize every
/// candidate on disk (so directory-ness is real), then assert our `IgnoreStack`
/// matches `git check-ignore` for each candidate.
///
/// `layers`: `(anchor_dir, gitignore_content)`, shallowest-first (anchor `""` =
/// repo root). `candidates`: `(path, is_dir)`.
fn assert_matches_git(tag: &str, layers: &[(&str, &str)], candidates: &[(&str, bool)]) {
    if !git_available() {
        assert!(
            skip_without_git_allowed(),
            "git_oracle[{tag}]: `git` not found — the oracle suite cannot grade without it; set TSV_GIT_ORACLE_SKIP=1 to skip on a host with no git"
        );
        eprintln!("git_oracle[{tag}]: `git` not found — skipping (TSV_GIT_ORACLE_SKIP=1)");
        return;
    }
    let repo = fresh_repo(tag);
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(&repo).unwrap();
    let run = |args: &[&str]| {
        let o = Command::new("git")
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    };
    run(&["init", "-q"]);
    run(&["config", "core.excludesFile", "/dev/null"]);

    let mut stack = IgnoreStack::new();
    for (anchor, content) in layers {
        let dir = if anchor.is_empty() {
            repo.clone()
        } else {
            repo.join(anchor)
        };
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(".gitignore"), content).unwrap();
        stack.push_gitignore(anchor, content);
    }

    for (path, is_dir) in candidates.iter().filter(|(p, _)| grades_here(p)) {
        let full = repo.join(path);
        if *is_dir {
            fs::create_dir_all(&full).unwrap();
        } else {
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(&full, b"x").unwrap();
        }
    }

    let mut mismatches = Vec::new();
    for (path, is_dir) in candidates.iter().filter(|(p, _)| grades_here(p)) {
        let ours = stack.is_ignored(path, PathKind::from_is_dir(*is_dir));
        let theirs = git_ignored(&repo, path);
        if ours != theirs {
            mismatches.push(format!("{path} (dir={is_dir}): ours={ours} git={theirs}"));
        }
    }
    let _ = fs::remove_dir_all(&repo);
    assert!(
        mismatches.is_empty(),
        "git_oracle[{tag}]: {} mismatch(es) vs `git check-ignore`:\n{}",
        mismatches.len(),
        mismatches.join("\n"),
    );
}

#[test]
fn nested_negation_and_parent_prune() {
    assert_matches_git(
        "nested",
        &[
            (
                "",
                "*.log\nbuild/\n!keep.log\n/rootonly.ts\nfloat.ts\nfoo/**\n!foo/keep.ts\na/**/\nlogs/**/\nbar/\n!bar/\n",
            ),
            ("a", "!*.log\nb/\n"),
            ("a/b", "!special.ts\n"),
        ],
        &[
            ("debug.log", false),
            ("keep.log", false),
            ("a/debug.log", false), // a/.gitignore !*.log re-includes
            ("rootonly.ts", false),
            ("a/rootonly.ts", false), // /rootonly.ts anchored to root only
            ("float.ts", false),
            ("a/float.ts", false),
            ("build", true),
            ("a/build/y.ts", false), // build/ floats to any depth
            ("foo", true),           // foo/** never matches foo itself
            ("foo/keep.ts", false),  // !foo/keep.ts re-includes
            ("foo/other.ts", false),
            ("a/b", true),
            ("a/b/special.ts", false), // parent a/b excluded => !special.ts can't re-include
            ("a/file.ts", false),      // a/**/ is dir-only, spares direct files
            ("a/c/file.ts", false),    // a/**/ excludes subdirs
            ("logs", true),
            ("logs/today.log", false),
            ("bar", true), // bar/ then !bar/ re-includes
            ("bar/x.ts", false),
        ],
    );
}

#[test]
fn glob_and_character_classes() {
    assert_matches_git(
        "glob",
        &[
            (
                "",
                "[a-c]at.ts\nfile[!0-9].ts\ncaret[^0-9].ts\nlit[ab^].ts\nweird[]].ts\ndash[a-].ts\na**b.ts\n**z.ts\nq?.ts\ngen/**/*.snap\ndeep/\nnest/*\n!nest/keep.ts\nstar*\n",
            ),
            ("deep", "!keep/\n"),
        ],
        &[
            ("aat.ts", false),
            ("dat.ts", false), // out of [a-c]
            ("fileX.ts", false),
            ("file5.ts", false),  // in [!0-9] excludes => not ignored
            ("caretA.ts", false), // [^0-9] negates like [!0-9]
            ("caret5.ts", false), // in [^0-9] excludes => not ignored
            ("lit^.ts", false),   // ^ is a literal member when not first
            ("lita.ts", false),
            ("litc.ts", false),   // out of [ab^]
            ("weird].ts", false), // []] matches literal ]
            ("dash-.ts", false),  // [a-] literal dash
            ("axxb.ts", false),   // a**b collapses to a*b
            ("ab.ts", false),
            ("fooz.ts", false), // **z floats
            ("q1.ts", false),
            ("q12.ts", false),
            ("gen/a/b.snap", false),
            ("gen/x.snap", false), // middle ** matches zero dirs
            ("deep/file.ts", false),
            ("deep/keep/inner.ts", false), // deep/ excluded => deeper !keep/ blocked
            ("nest/a.ts", false),
            ("nest/keep.ts", false), // !nest/keep.ts re-includes
            ("starfish", false),
        ],
    );
}

#[test]
fn gitignore_doc_cascade() {
    // The canonical gitignore(5) example: "exclude everything except foo/bar".
    assert_matches_git(
        "cascade",
        &[("", "/*\n!/foo\n/foo/*\n!/foo/bar\nx/**/**/y.ts\n")],
        &[
            ("a.ts", false),
            ("top/inner.ts", false),
            ("foo", true),
            ("foo/x.ts", false),
            ("foo/bar", true),
            ("foo/bar/deep.ts", false),
            ("foo/bar/sub/deep.ts", false),
            ("x/y.ts", false),
            ("x/m/y.ts", false),
            ("x/m/n/y.ts", false),
        ],
    );
}

/// The parse-level rules the unit tests pin by hand, held against git itself: a
/// leading BOM (skipped, so the first rule still applies), CRLF endings, trailing
/// spaces trimmed unless escaped, a trailing backslash as an invalid pattern, escaped
/// specials as literals, an escaped slash as a separator, an empty segment (`foo//`)
/// and an unterminated class as never-matching patterns, and a range whose low end is
/// a plain member even when the range itself is empty (`[z-a]`).
#[test]
fn parse_level_rules_match_git() {
    assert_matches_git(
        "parse_rules",
        &[(
            "",
            "\u{feff}bomfirst.ts\ncrlf.ts\r\nspaced.ts   \nesc\\ \nbar\\\n\\#hash.ts\n\\!bang.ts\na\\*b.ts\nsub\\/slash.ts\nfoo//\nq[bc.ts\nx[z-a].ts\ncs[/a].ts\nce[\\/a].ts\nnul.ts\0junk\n",
        )],
        &[
            ("bomfirst.ts", false), // the BOM is not part of the pattern
            ("crlf.ts", false),
            ("spaced.ts", false),
            ("esc ", false), // an escaped trailing space is kept
            ("esc", false),
            ("bar", false), // `bar\` is invalid and matches nothing
            ("bar\\", false),
            ("#hash.ts", false),
            ("!bang.ts", false),
            ("a*b.ts", false),
            ("axb.ts", false),
            ("sub/slash.ts", false), // `\/` is a separator
            ("foo/a.ts", false),     // `foo//` never matches `foo/`
            ("foo", true),
            ("q[bc.ts", false), // an unterminated class matches nothing, not a literal `[`
            ("xz.ts", false),   // the low end of `[z-a]` is a member
            ("xa.ts", false),
            ("xb.ts", false),
            ("csa.ts", false), // a `/` in a class is a member, not a separator
            ("cs/.ts", false),
            ("sub/csa.ts", false), // and the slash anchors the pattern
            ("cea.ts", false),     // an escaped one too
            ("nul.ts", false),     // a pattern ends at its first NUL
            ("nul.tsjunk", false),
        ],
    );
}

/// Bracket classes read in `wildmatch`'s order: an escape resolves before a `-` is
/// read (`[\a-c]` is a range), an escaped `-` is a member, a range's high end may be
/// escaped, a leading `]` is a member that can open a range, and an escaped high end
/// that swallows the `]` leaves the class unterminated (the rule matches nothing).
#[test]
fn bracket_class_escapes_and_ranges_match_git() {
    assert_matches_git(
        "class_escapes",
        &[(
            "",
            "c1[\\a-c].ts\nc2[a-\\c].ts\nc4[a\\-c].ts\nc5[\\\\-\\]].ts\nc6[!\\a-c].ts\nd6[]-a].ts\nd7[\\z-a].ts\ne1[\\-c].ts\nr1[[-\\].ts\n",
        )],
        &[
            ("c1a.ts", false),
            ("c1b.ts", false),
            ("c1-.ts", false),
            ("c1d.ts", false),
            ("c2b.ts", false),
            ("c2-.ts", false),
            ("c4-.ts", false),
            ("c4b.ts", false),
            ("c4\\.ts", false),
            ("c5\\.ts", false),
            ("c5].ts", false),
            ("c5-.ts", false),
            ("c6b.ts", false),
            ("c6-.ts", false),
            ("c6d.ts", false),
            ("d6^.ts", false),
            ("d6-.ts", false),
            ("d6].ts", false),
            ("d7z.ts", false),
            ("d7a.ts", false),
            ("d7-.ts", false),
            ("e1-.ts", false),
            ("e1a.ts", false),
            ("e1c.ts", false),
            ("r1[.ts", false),
            ("r1\\.ts", false),
        ],
    );
}

/// `**` bounded by an escaped slash: the zero-directory shortcut is taken across a
/// bare slash only, so `**\/` must match at least one directory, while an escaped
/// slash ahead of `**` changes nothing. A segment of three stars is a double star.
#[test]
fn escaped_slash_after_double_star_and_star_runs_match_git() {
    assert_matches_git(
        "starstar_escaped",
        &[(
            "",
            "**\\/f3.ts\na4\\/**\\/b4.ts\na11\\/**/b11.ts\na17/**\\/b17.ts\n**\\/d18/\na13/***/b13.ts\n",
        )],
        &[
            ("f3.ts", false),
            ("s/f3.ts", false),
            ("s/t/f3.ts", false),
            ("a4/b4.ts", false),
            ("a4/x/b4.ts", false),
            ("a11/b11.ts", false),
            ("a17/b17.ts", false),
            ("a17/x/b17.ts", false),
            ("d18/x.ts", false),
            ("s/d18/x.ts", false),
            ("a13/b13.ts", false),
            ("a13/x/y/b13.ts", false),
        ],
    );
}

/// Patterns holding several `**`, matched by forward reachability rather than a
/// split-point search: leading, interior, adjacent and trailing double stars, each
/// consuming zero or more directories (a trailing one at least one), against paths
/// that align every way, plus a deep miss.
#[test]
fn several_double_stars_match_git() {
    let deep_miss = format!("{}/x.ts", ["d"; 24].join("/"));
    assert_matches_git(
        "multi_starstar",
        &[(
            "",
            "m/**/n/**/o.ts\n**/p/**/q.ts\nr/**/**/s.ts\n**/t/**\nu/**/v/**/\n**/d/**/d/**/d/**/d/**/d/**/d/**/e/\n",
        )],
        &[
            ("m/n/o.ts", false),
            ("m/x/n/o.ts", false),
            ("m/n/y/o.ts", false),
            ("m/x/y/n/z/o.ts", false),
            ("m/o.ts", false),
            ("m/n/x/n/o.ts", false),
            ("p/q.ts", false),
            ("x/p/q.ts", false),
            ("x/p/y/q.ts", false),
            ("x/p/y/p/z/q.ts", false),
            ("q.ts", false),
            ("p/x.ts", false),
            ("r/s.ts", false),
            ("r/x/y/s.ts", false),
            ("t", true),
            ("t/x.ts", false),
            ("x/t/y/z.ts", false),
            ("u/v/x.ts", false),
            ("u/v/w", true),
            ("u/a/v/b/c.ts", false),
            ("u/v.ts", false),
            ("d/d/d/d/d/d/e/x.ts", false),
            ("d/d/d/d/d/e/x.ts", false),
            (&deep_miss, false),
        ],
    );
}

/// A bare `\r` ends the file's last line the way it ends a CRLF one: git reads the
/// file as if it closed with a newline, so the final rule applies.
#[test]
fn bare_carriage_return_at_eof_matches_git() {
    assert_matches_git(
        "cr_eof",
        &[("", "a.ts\ncr_eof.ts\r")],
        &[("cr_eof.ts", false), ("a.ts", false), ("other.ts", false)],
    );
}

/// The Windows skip rule, graded on every host: it decides which candidates the Windows
/// leg drops, so a silent widening there would shrink that leg's coverage with nothing
/// to show for it. The kept names are the ones whose punctuation only *looks* reserved.
#[test]
fn windows_representability_pins_the_skipped_names() {
    for name in [
        "esc ",       // a trailing space Win32 normalizes away
        "bar\\",      // a separator there, not a name byte
        "a*b.ts",     // a reserved character
        "nul.ts",     // a device stem, whatever the extension
        "nul.tsjunk", //
        "c4\\.ts",    // git-for-Windows would read these as `c4/.ts`
        "c5\\.ts",    //
        "r1\\.ts",    //
    ] {
        assert!(
            !windows_representable(name),
            "{name:?} should be skipped on the windows leg"
        );
    }
    for name in [
        "q[bc.ts",
        "d6].ts",
        "d6^.ts",
        "#hash.ts",
        "!bang.ts",
        "spaced.ts",
        "cs/.ts",
        "sub/x.ts",
        "foo",
        "esc",
    ] {
        assert!(windows_representable(name), "{name:?} should still grade");
    }
}

/// Seeded random rule sets of several `**` each — anchored or floating, directory-only
/// or not, negated or not, with `?`, classes and `*` in the neighbouring segments —
/// against random directory trees, every candidate graded by git.
#[test]
fn seeded_double_star_rules_match_git() {
    let mut seed: u64 = 0x5eed;
    let mut below = |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).unwrap_or(0) % n
    };
    let segment_alphabet = ["**", "**", "a", "b", "*", "?", "[ab]", "[!a]", "c*", "*b"];
    let name_alphabet = ["a", "b", "c", "ab", "ba", "cb"];
    for case in 0..12 {
        let mut rules = String::new();
        for _ in 0..=below(3) {
            let len = 2 + below(6);
            let mut segments: Vec<&str> = (0..len)
                .map(|_| segment_alphabet[below(segment_alphabet.len())])
                .collect();
            let first = below(len);
            segments[first] = "**";
            segments[(first + 1 + below(len - 1)) % len] = "**";
            if below(5) == 0 {
                rules.push('!');
            }
            if below(3) == 0 {
                rules.push('/');
            }
            rules.push_str(&segments.join("/"));
            if below(3) == 0 {
                rules.push('/');
            }
            rules.push('\n');
        }
        // a consistent tree: every ancestor a directory, no path both a file and a dir
        let mut kinds: BTreeMap<String, bool> = BTreeMap::new();
        for _ in 0..30 {
            let depth = 1 + below(6);
            let names: Vec<&str> = (0..depth)
                .map(|_| name_alphabet[below(name_alphabet.len())])
                .collect();
            let is_dir = below(2) == 0;
            let path = names.join("/");
            let ancestors: Vec<String> = (1..depth).map(|k| names[..k].join("/")).collect();
            let conflicts = ancestors.iter().any(|a| kinds.get(a) == Some(&false))
                || kinds.get(&path).is_some_and(|d| *d != is_dir)
                || (!is_dir && kinds.keys().any(|k| k.starts_with(&format!("{path}/"))));
            if conflicts {
                continue;
            }
            for ancestor in ancestors {
                kinds.insert(ancestor, true);
            }
            kinds.insert(path, is_dir);
        }
        let candidates: Vec<(&str, bool)> = kinds.iter().map(|(p, d)| (p.as_str(), *d)).collect();
        assert_matches_git(
            &format!("seeded_starstar_{case}"),
            &[("", &rules)],
            &candidates,
        );
    }
}
