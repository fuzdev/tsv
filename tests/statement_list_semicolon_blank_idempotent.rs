//! Blank lines around a comment and a `;` that prints nothing, over every statement list and the
//! class body (`typescript/statements/empty_statement_comment_blank`, its `_no_blank` twin and
//! `class/stray_semicolon_no_blank`): the combinations are too many for a fixture, and
//! prettier hoists the blank above the comment in some of them.
//!
//! Where the blank goes is not graded here, nor that it is there at all (the fixtures hold that).
//! Four things hold wherever it does: one pass settles, no comment is lost or printed twice, no
//! blank line is doubled or left at the end of a list, and none is printed for a source that holds
//! none.

const HOSTS: &[(&str, &str)] = &[
    ("", "\n"),
    ("{\n", "\n}\n"),
    ("function f() {\n", "\n}\n"),
    ("const f = () => {\n", "\n};\n"),
    ("class A {\nstatic {\n", "\n}\n}\n"),
    ("namespace N {\n", "\n}\n"),
    ("switch (a) {\ncase 1:\n", "\n}\n"),
    ("switch (a) {\ncase 1:\n", "\ndefault:\n}\n"),
];
const STATEMENTS: &[&str] = &["", "a()", "a();", "const b = 1", "{\n}", "class B {}"];
const COMMENTS: &[&str] = &[
    "",
    " // c",
    "\n// c",
    " /* c */",
    "\n/* c */",
    "\n// c\n// d",
    " // c\n// d",
    "\n\n// c",
];
const NEXT: &[&str] = &["y();", "", "// e\ny();", "// e", ";\ny();", ";\n\ny();"];

const CLASS_HOSTS: &[(&str, &str)] = &[("class A {\n", "\n}\n"), ("a = class {\n", "\n};\n")];
const MEMBERS: &[&str] = &[
    "",
    "a() {}",
    "a = 1",
    "a = 1;",
    "declare a: 1",
    "static {}",
    "[k: a]: b",
];
const NEXT_MEMBER: &[&str] = &[
    "b() {}",
    "",
    "// e\nb() {}",
    "// e",
    ";\nb() {}",
    ";\n\nb() {}",
];

/// How often each comment the cases are built from stands in `text`.
fn census(text: &str) -> [usize; 4] {
    ["// c", "/* c */", "// d", "// e"].map(|comment| text.matches(comment).count())
}

/// The number of blank lines in `text`.
fn blanks(text: &str) -> usize {
    text.trim()
        .lines()
        .filter(|line| line.trim().is_empty())
        .count()
}

/// Why `source` breaks one of the four rules, if it does.
fn failure(source: &str) -> Option<String> {
    let once = tsv_ts::format(source).expect("the case formats");
    let twice = tsv_ts::format(&once).expect("the output formats");
    let lines: Vec<&str> = once.lines().map(str::trim).collect();
    let stray = lines.windows(2).any(|pair| {
        pair[0].is_empty() && (pair[1].is_empty() || pair[1] == "}" || pair[1] == "};")
    }) || lines.last().is_some_and(|line| line.is_empty());
    let why = if once != twice {
        "two passes"
    } else if census(source) != census(&once) {
        "a comment lost or doubled"
    } else if stray {
        "a stray blank line"
    } else if blanks(source) == 0 && blanks(&once) > 0 {
        "a blank line the source has none of"
    } else {
        return None;
    };
    Some(format!(
        "{why}: {source:?}\n  pass 1 {once:?}\n  pass 2 {twice:?}"
    ))
}

/// The failures over every case of one kind of list.
fn sweep(hosts: &[(&str, &str)], items: &[&str], next: &[&str]) -> (usize, Vec<String>) {
    let mut failures = Vec::new();
    let mut count = 0;
    for (open, close) in hosts {
        for item in items {
            for comment in COMMENTS {
                for above in ["\n", "\n\n"] {
                    for below in ["\n", "\n\n"] {
                        for next in next {
                            count += 1;
                            failures.extend(failure(&format!(
                                "{open}{item}{comment}{above};{below}{next}{close}"
                            )));
                        }
                    }
                }
            }
        }
    }
    (count, failures)
}

fn assert_no_failure((count, failures): (usize, Vec<String>)) {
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

#[test]
fn a_blank_beside_a_dropped_semicolon_settles_in_one_pass() {
    assert_no_failure(sweep(HOSTS, STATEMENTS, NEXT));
}

#[test]
fn a_blank_beside_a_stray_class_semicolon_settles_in_one_pass() {
    assert_no_failure(sweep(CLASS_HOSTS, MEMBERS, NEXT_MEMBER));
}

/// A blank between a comment and its dropped `;` parts the comment from the one that ends the
/// list. Prettier drops it there, so no fixture holds the authoring.
#[test]
fn a_blank_ahead_of_a_dropped_semicolon_parts_two_comments() {
    for (source, expected) in [
        (
            "{\na();\n// c\n\n;\n// e\n}\n",
            "{\n\ta();\n\t// c\n\n\t// e\n}\n",
        ),
        ("a();\n// c\n\n;\n;\n// e\n", "a();\n// c\n\n// e\n"),
        (
            "namespace N {\na();\n// c\n\n;\n// e\n}\n",
            "namespace N {\n\ta();\n\t// c\n\n\t// e\n}\n",
        ),
        // CONTROL: no blank, so none is printed
        ("a();\n// c\n;\n;\n// e\n", "a();\n// c\n// e\n"),
    ] {
        assert_eq!(tsv_ts::format(source).expect("the case formats"), expected);
    }
}

/// A frozen property whose `;` sits below a `//` prints the gap in its slice, so the blank there
/// is not printed again below the `;`.
#[test]
fn a_blank_in_a_frozen_property_is_printed_once() {
    let source = "class A {\n// prettier-ignore\na  =  1 // c\n\n;\nb() {}\n}\n";
    assert_eq!(
        tsv_ts::format(source).expect("the case formats"),
        "class A {\n\t// prettier-ignore\n\ta  =  1 // c\n\n;\n\tb() {}\n}\n"
    );
}

/// A type alias's `;` prints in its frozen slice, and the blank above that `;` is read below the
/// `export` around it too, as in prettier.
#[test]
fn a_blank_in_a_frozen_exported_type_is_kept_below_it() {
    let source = "export\n// prettier-ignore\ntype A  = 1\n\n;\nb();\n";
    assert_eq!(
        tsv_ts::format(source).expect("the case formats"),
        "export\n\t// prettier-ignore\n\ttype A  = 1\n\n;\n\nb();\n"
    );
}
