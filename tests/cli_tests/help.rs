//! The help text: one hand-written source (`crates/tsv_cli/help/*.txt`), printed byte for
//! byte by the native CLI for every spelling argh reads as a help request, and carried by
//! the JS mirror (`crates/tsv_wasm/npm/cli.js`) in a region generated from the same files.

use std::fs;
use std::path::Path;

use crate::common::tsv;

/// Each help text: the `cli.js` constant that carries it and its file under
/// `crates/tsv_cli/help/`.
const HELP_FILES: [(&str, &str); 4] = [
    ("HELP", "top"),
    ("FORMAT_HELP", "format"),
    ("PARSE_HELP", "parse"),
    ("STRIP_HELP", "strip"),
];

/// The first line of the generated region in `cli.js`.
const REGION_BEGIN: &str = "// BEGIN GENERATED HELP";

/// The last line of the generated region in `cli.js`.
const REGION_END: &str = "// END GENERATED HELP";

/// Test helper; panicking on a missing file is the desired behavior.
fn help_file(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("crates/tsv_cli/help")
        .join(format!("{name}.txt"));
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `text` as the body of a JS template literal: the three sequences a template reads
/// specially escaped, every other byte verbatim.
fn template_body(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('`', "\\`")
        .replace("${", "\\${")
}

/// The generated region, both marker lines included.
fn render_region() -> String {
    let mut region = format!(
        "{REGION_BEGIN} - `npm run help:update` writes this region from\n\
         // crates/tsv_cli/help/*.txt, the one source of both tsv bins' help: edit those.\n"
    );
    for (index, (constant, file)) in HELP_FILES.iter().enumerate() {
        if index > 0 {
            region.push('\n');
        }
        region.push_str("const ");
        region.push_str(constant);
        region.push_str(" = `");
        region.push_str(&template_body(&help_file(file)));
        region.push_str("`;\n");
    }
    region.push_str(REGION_END);
    region.push('\n');
    region
}

/// `cli.js`'s help region is the help files, rendered — the one way the two bins' help
/// cannot drift. `npm run help:update` (this test with `TSV_HELP_UPDATE=1`) rewrites it.
#[test]
fn test_cli_js_help_region_is_fresh() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/tsv_wasm/npm/cli.js");
    let source = fs::read_to_string(&path).expect("read cli.js");
    let begin = source
        .find(REGION_BEGIN)
        .expect("cli.js holds the generated help region's first line");
    let end = source[begin..]
        .find(REGION_END)
        .map(|at| begin + at + REGION_END.len() + 1)
        .expect("cli.js holds the generated help region's last line");
    let rendered = format!("{}{}{}", &source[..begin], render_region(), &source[end..]);
    if std::env::var_os("TSV_HELP_UPDATE").is_some_and(|v| v == "1") {
        fs::write(&path, &rendered).expect("write cli.js");
        return;
    }
    assert!(
        source == rendered,
        "crates/tsv_wasm/npm/cli.js's help region is stale against crates/tsv_cli/help/*.txt: \
         run `npm run help:update`"
    );
}

/// The help is plain text a terminal shows as written: ASCII (`cli.js` ships ASCII-only),
/// no line wider than 80 columns, no tab, ending in one newline.
#[test]
fn test_help_files_are_plain_narrow_ascii() {
    for (_, file) in HELP_FILES {
        let text = help_file(file);
        assert!(text.is_ascii(), "{file}.txt holds a non-ASCII character");
        assert!(!text.contains('\t'), "{file}.txt holds a tab");
        assert!(
            text.ends_with('\n') && !text.ends_with("\n\n"),
            "{file}.txt ends in one newline"
        );
        for line in text.lines() {
            assert!(
                line.len() <= 80,
                "{file}.txt: a line past 80 columns: {line}"
            );
        }
    }
}

/// Every argv argh reads as a help request prints the help file of the command it names,
/// byte for byte — whichever help word, wherever it stands, a `--` before the
/// subcommand, a flag argh parsed beside it.
#[test]
fn test_every_help_spelling_prints_its_commands_file() {
    let rows: [(&[&str], &str); 14] = [
        (&["--help"], "top"),
        (&["help"], "top"),
        (&["help", "help"], "top"),
        (&["help", "format"], "format"),
        (&["--help", "format"], "format"),
        (&["format", "--help"], "format"),
        (&["format", "help"], "format"),
        (&["format", "--check", "help", "extra"], "format"),
        (&["--version", "help", "format"], "format"),
        (&["--help", "--", "format"], "format"),
        (&["parse", "--help"], "parse"),
        (&["help", "parse"], "parse"),
        (&["strip", "help"], "strip"),
        (&["help", "strip"], "strip"),
    ];
    for (args, file) in rows {
        let output = tsv(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            help_file(file),
            "{args:?} prints {file}.txt"
        );
        assert!(output.stderr.is_empty(), "{args:?}");
    }
}
