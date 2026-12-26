//! Comments behind a link's `.` or `?.`, over heads, lookups and what follows them
//! (`typescript/expressions/member/prettier_ignore_after_dot*` and `computed_*_after_dot*`): each
//! comment of the source is in the output once, and one pass settles.
//!
//! Not fixtures alone: the lookup's `[` prints from more than one place, picked by the kind of its
//! key, by the comments ahead of the `?.` and by its place in the chain, and a place that skips the
//! run drops a comment. A target that ends in an optional lookup is one more, which Svelte's parser
//! rejects.

const HEADS: &[&str] = &["x", "x()", "x.y()", "x[0]", "this", "(x // h\n)"];
/// Ahead of the `?.`.
const BEFORE: &[&str] = &["", " // a\n", "\n// a\n", "\n/* a */\n", " /* a */"];
/// Behind it.
const BEHIND: &[&str] = &[
    "// prettier-ignore\n",
    "/* prettier-ignore */ ",
    "/* prettier-ignore */\n",
    "\n// prettier-ignore\n",
    "\n/* prettier-ignore */ ",
    "/* b */ // prettier-ignore\n",
    "// prettier-ignore\n/* b */ ",
    "\n/* prettier-ignore */\n/* b */ ",
];
const LOOKUPS: &[&str] = &["[k]", "[0]", "['k']", "[k + 1]", "k", "#k"];
const TAILS: &[&str] = &["", "()", "!", ".z", ".z()", "[1]", " = 1"];
const HOSTS: &[(&str, &str)] = &[("", ";\n"), ("v = ", ";\n"), ("f(", ", w);\n")];

/// The comments the cases are built from, and how often each stands in `text`.
fn census(text: &str) -> Vec<usize> {
    [
        "// h",
        "// a",
        "/* a */",
        "/* b */",
        "// prettier-ignore",
        "/* prettier-ignore */",
    ]
    .iter()
    .map(|comment| text.matches(comment).count())
    .collect()
}

#[test]
fn a_run_behind_the_dot_is_printed_once_and_settles() {
    let mut failures = Vec::new();
    let mut count = 0;
    for head in HEADS {
        for before in BEFORE {
            for behind in BEHIND {
                for lookup in LOOKUPS {
                    for tail in TAILS {
                        for (open, close) in HOSTS {
                            let source =
                                format!("{open}{head}{before}?.{behind}{lookup}{tail}{close}");
                            let once = tsv_ts::format(&source).expect("the case formats");
                            count += 1;
                            let twice = tsv_ts::format(&once).expect("the output formats");
                            if census(&source) != census(&once) || once != twice {
                                failures.push(format!(
                                    "{source:?}\n  pass 1 {once:?}\n  pass 2 {twice:?}"
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {count} cases:\n{}",
        failures.len(),
        failures
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
