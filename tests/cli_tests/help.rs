//! The help text: one hand-written source (`crates/tsv_cli/help/*.txt`), printed byte for
//! byte by the native CLI for every spelling argh reads as a help request, and carried by
//! the JS mirror (`crates/tsv_wasm/npm/cli.js`) in a region generated from the same files.

use std::fs;
use std::path::{Path, PathBuf};

use crate::common::tsv;

/// The directory of the help files.
fn help_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/tsv_cli/help")
}

/// The commands with a help file, by name: every file in the directory but the top level's,
/// sorted. Read from disk, so a new file is held to every test here; that each command has
/// one is held by the CLI's own `every_command_prints_its_own_help`, which reads argh's
/// command list.
fn command_help_files() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(help_dir())
        .expect("read the help directory")
        .map(|entry| {
            let path = entry.expect("read a help directory entry").path();
            assert!(
                path.extension().is_some_and(|e| e == "txt"),
                "{}: not a help text",
                path.display()
            );
            path.file_stem()
                .expect("a help file's name")
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name != TOP)
        .collect();
    names.sort_unstable();
    names
}

/// The top level's help file, whose constant in `cli.js` is `HELP`; a command's is
/// `<COMMAND>_HELP`.
const TOP: &str = "top";

/// The first line of the generated region in `cli.js`.
const REGION_BEGIN: &str = "// BEGIN GENERATED HELP";

/// The last line of the generated region in `cli.js`.
const REGION_END: &str = "// END GENERATED HELP";

/// Test helper; panicking on a missing file is the desired behavior.
fn help_file(name: &str) -> String {
    let path = help_dir().join(format!("{name}.txt"));
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `text` as the body of a JS template literal: the three sequences a template reads
/// specially escaped, every other byte verbatim.
fn template_body(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('`', "\\`")
        .replace("${", "\\${")
}

/// Append `file`'s text to `region` as the declaration of `constant`.
fn push_text(region: &mut String, constant: &str, file: &str) {
    region.push_str("const ");
    region.push_str(constant);
    region.push_str(" = `");
    region.push_str(&template_body(&help_file(file)));
    region.push_str("`;\n");
}

/// The generated region, both marker lines included.
fn render_region() -> String {
    let mut region = format!(
        "{REGION_BEGIN} - `npm run help:update` writes this region from\n\
         // crates/tsv_cli/help/*.txt, the one source of both tsv bins' help: edit those.\n"
    );
    push_text(&mut region, "HELP", TOP);
    for command in command_help_files() {
        region.push('\n');
        let constant = format!("{}_HELP", command.to_ascii_uppercase());
        push_text(&mut region, &constant, &command);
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
    let mut files = command_help_files();
    files.push(TOP.to_string());
    for file in files {
        let text = help_file(&file);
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

/// Each command's help file is what `tsv <command> --help` prints, so none names a command
/// `tsv` doesn't have.
#[test]
fn test_every_help_file_is_its_commands_help() {
    for command in command_help_files() {
        let output = tsv(&[&command, "--help"]);
        assert_eq!(output.status.code(), Some(0), "{command}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            help_file(&command),
            "tsv {command} --help prints {command}.txt"
        );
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
