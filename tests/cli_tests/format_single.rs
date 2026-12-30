//! `tsv format` in single-input mode (`--content` / `--stdin`): the per-language
//! routes, `--check`, `--parser js`, the `--source-type` axis and its refusals, the flags path
//! mode owns, and the byte-level input contracts (empty input, CRLF folding, invalid
//! UTF-8).

use std::fs;
use std::process::Command;

use crate::common::{FORMATTED_TS, UNFORMATTED_TS, built_tsv, temp_dir, tsv, tsv_stdin};

#[test]
fn test_format_command_typescript() {
    let output = tsv(&[
        "format",
        "--content",
        "const    x    =    42;",
        "--parser",
        "typescript",
    ]);

    assert!(output.status.success(), "Format command should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Should normalize whitespace
    assert!(
        stdout.contains("const x = 42;"),
        "Should format TypeScript code"
    );
}

#[test]
fn test_format_command_svelte() {
    let output = tsv(&[
        "format",
        "--content",
        "<div>test</div>",
        "--parser",
        "svelte",
    ]);

    assert!(output.status.success(), "Format command should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("<div>test</div>"),
        "Should format Svelte code"
    );
}

#[test]
fn test_format_command_css() {
    let output = tsv(&["format", "--content", "body{color:red;}", "--parser", "css"]);

    assert!(output.status.success(), "Format command should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Should format CSS with proper spacing
    assert!(stdout.contains("color: red;"), "Should format CSS code");
}

#[test]
fn test_format_source_type_script() {
    // `await => 1` is a single-param arrow at Script goal; formats with arrowParens.
    let output = tsv(&[
        "format",
        "--content",
        "await => 1;",
        "--parser",
        "typescript",
        "--source-type",
        "script",
    ]);

    assert!(output.status.success(), "Script-goal format should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("(await) => 1;"),
        "Should format the `await` arrow param: {stdout}"
    );
}

#[test]
fn test_format_source_type_invalid_value() {
    let output = tsv(&[
        "format",
        "--content",
        "x;",
        "--parser",
        "typescript",
        "--source-type",
        "bogus",
    ]);

    // a usage error exits 2, in every command
    assert_eq!(
        output.status.code(),
        Some(2),
        "Invalid --source-type should exit 2 for format"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("invalid --source-type"),
        "Should report invalid --source-type: {stderr}"
    );
}

#[test]
fn test_format_source_type_rejected_in_path_mode() {
    // `--source-type` is content/stdin-only; with a path argument it's a usage error
    // (path mode resolves the source type per file — see the fallback test above).
    let dir = temp_dir("format_source_type_path");
    let file = dir.join("a.ts");
    fs::write(&file, "const x = 1;\n").expect("write temp file");

    let output = tsv(&[
        "format",
        "--source-type",
        "script",
        file.to_str().expect("utf8 path"),
    ]);

    assert_eq!(
        output.status.code(),
        Some(2),
        "`--source-type` with a path should be a usage error"
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: --source-type applies to --content/--stdin; a file path's goal is its extension's (.mjs/.mts a module, any other JS/TS extension the module grammar retried as a script)\n",
        "Should explain the path-mode restriction"
    );
}

/// `--parser` names what `--content` and `--stdin` are read as, JS apart from TypeScript, with
/// `--source-type` independent of it, and `js` is no check that the source is JS.
#[test]
fn test_format_parser_names_js() {
    const SOURCE: &str = "f(a<b, c>(d));";
    const AS_JS: &str = "f(a < b, c > d);\n";
    const AS_TS: &str = "f(a<b, c>(d));\n";
    for (parser, source, expected) in [
        ("js", SOURCE, AS_JS),
        ("typescript", SOURCE, AS_TS),
        ("ts", SOURCE, AS_TS),
        ("js", "let a:T", "let a: T;\n"),
    ] {
        for goal in [
            &[][..],
            &["--source-type", "script"][..],
            &["--source-type", "module"][..],
        ] {
            let args = [&["format", "--parser", parser][..], goal].concat();
            let stdin = tsv_stdin(&[&args[..], &["--stdin"]].concat(), source);
            let content = tsv(&[&args[..], &["--content", source]].concat());
            for output in [stdin, content] {
                assert_eq!(output.status.code(), Some(0), "{args:?}");
                assert_eq!(
                    String::from_utf8_lossy(&output.stdout),
                    expected,
                    "{args:?}"
                );
            }
            let check = tsv(&[&args[..], &["--check", "--content", expected]].concat());
            assert_eq!(check.status.code(), Some(0), "{args:?} --check");
        }
    }
    // the goal is the flag's in JS too
    let sloppy = "with (o) f(a < b, c > (d));";
    let args = ["format", "--parser", "js", "--content", sloppy];
    let unset = tsv(&args);
    assert_eq!(unset.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&unset.stdout),
        "with (o) f(a < b, c > d);\n"
    );
    let module = tsv(&[&args[..], &["--source-type", "module"]].concat());
    assert_eq!(module.status.code(), Some(2));
}

/// The refusals around `--parser js`: any other spelling of it, a path beside `format`, a
/// language with no source type, and `strip`, which takes no parser.
#[test]
fn test_parser_js_refusals() {
    let unknown_parser = |value: &str| {
        format!(
            "Error parsing option '--parser' with value '{value}': Unknown parser type: '{value}'. Valid types: svelte, typescript, js, css\n\nRun tsv --help for more information.\n"
        )
    };
    let mut rows: Vec<(Vec<&str>, String)> = Vec::new();
    for command in ["format", "parse"] {
        for value in ["JS", "javascript", "jsx", "mjs"] {
            rows.push((
                vec![command, "--content", "x", "--parser", value],
                unknown_parser(value),
            ));
        }
        rows.push((
            vec![command, "--content", "x"],
            "Error: --content requires --parser <svelte|typescript|js|css>\n".to_string(),
        ));
        rows.push((
            vec![command, "--stdin"],
            "Error: --stdin requires --parser <svelte|typescript|js|css>\n".to_string(),
        ));
        rows.push((
            vec![
                command,
                "--content",
                "x",
                "--parser",
                "css",
                "--source-type",
                "script",
            ],
            "Error: --source-type is only supported for typescript and js (the css parser has no source type)\n"
                .to_string(),
        ));
    }
    rows.push((
        vec!["format", "--parser", "js", "no_such_file.js"],
        "Error: --parser applies to --content/--stdin; file paths use extension detection\n"
            .to_string(),
    ));
    rows.push((
        vec!["strip", "--content", "x", "--parser", "js"],
        "Unrecognized argument: --parser\n\nRun tsv --help for more information.\n".to_string(),
    ));
    for (args, expected) in rows {
        let output = tsv(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            expected,
            "{args:?}"
        );
    }
}

#[test]
fn test_format_missing_parser() {
    let output = tsv(&["format", "--content", "<div>test</div>"]);

    assert_eq!(
        output.status.code(),
        Some(2),
        "Format without --parser is a usage error"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--parser") || stderr.contains("Error"),
        "Should report missing parser option"
    );
}

#[test]
fn test_format_check_content_dirty_exits_one() {
    let output = tsv(&[
        "format",
        "--check",
        "--content",
        "const   x   =   1;\n",
        "--parser",
        "typescript",
    ]);
    assert_eq!(output.status.code(), Some(1));
    // Check mode never prints content
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "");
}

#[test]
fn test_format_check_content_clean_exits_zero() {
    let output = tsv(&[
        "format",
        "--check",
        "--content",
        FORMATTED_TS,
        "--parser",
        "typescript",
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "");
}

#[test]
fn test_format_jobs_with_content_errors() {
    let output = tsv(&[
        "format",
        "--jobs",
        "2",
        "--content",
        FORMATTED_TS,
        "--parser",
        "typescript",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--jobs"));
}

/// A `--source-type` the parser has no goal for is refused before stdin is read, so the
/// refusal cannot hang on a writer that has not finished — an open, empty stdin here.
#[test]
fn test_stdin_source_type_refusal_does_not_wait_for_input() {
    use std::process::Stdio;
    for (args, code) in [
        (
            &[
                "format",
                "--stdin",
                "--parser",
                "css",
                "--source-type",
                "module",
            ][..],
            2,
        ),
        (
            &[
                "parse",
                "--stdin",
                "--parser",
                "svelte",
                "--source-type",
                "script",
            ][..],
            2,
        ),
    ] {
        let mut child = Command::new(built_tsv())
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn tsv");
        // stdin stays open and empty: a refusal that read first would wait here forever
        let started = std::time::Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().expect("try_wait") {
                break status;
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(5),
                "{args:?} waited on stdin instead of refusing"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        let output = child.wait_with_output().expect("wait");
        assert_eq!(status.code(), Some(code), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains(&format!("{} is only supported for typescript", args[4])),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn test_format_stdin_to_stdout() {
    let output = tsv_stdin(
        &["format", "--stdin", "--parser", "typescript"],
        UNFORMATTED_TS,
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), FORMATTED_TS);
}

#[test]
fn test_format_check_stdin_dirty_exits_one() {
    // --check + --stdin (editor-integration path): unformatted input exits 1.
    let output = tsv_stdin(
        &["format", "--check", "--stdin", "--parser", "typescript"],
        UNFORMATTED_TS,
    );
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn test_format_source_type_module_rejects_script_only_content() {
    // A SET source type is exact — no fallback. `with` stays a strict-mode error.
    let output = tsv(&[
        "format",
        "--content",
        "with (a) { b; }",
        "--parser",
        "typescript",
        "--source-type",
        "module",
    ]);

    assert_eq!(
        output.status.code(),
        Some(2),
        "an explicit module source type must not fall back"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("The 'with' statement is not allowed in strict mode"),
        "should report the strict-mode error: {stderr}"
    );
}

#[test]
fn test_format_content_unset_source_type_falls_back_to_script() {
    // The `--content` arm is a different call site from path mode
    // (the one-shot `tsv_ts::format`, not a worker's `Formatter`), so the fallback is
    // pinned there too: an UNSET source type formats a script-only source.
    let output = tsv(&[
        "format",
        "--content",
        "with (a) { b }",
        "--parser",
        "typescript",
    ]);

    assert_eq!(
        output.status.code(),
        Some(0),
        "an unset source type must retry as a script: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "with (a) {\n\tb;\n}\n"
    );
}

#[test]
fn test_source_type_refused_on_a_goalless_language() {
    // Svelte hard-wires `Module` and CSS has no goal, so a `--source-type` there is
    // a request that cannot be honored — an error on both commands, as on every
    // binding, never a silent drop. Both commands exit 2, the usage-error code.
    let parse = tsv(&[
        "parse",
        "--content",
        "<div />",
        "--parser",
        "svelte",
        "--source-type",
        "script",
    ]);
    assert_eq!(
        parse.status.code(),
        Some(2),
        "parse: --source-type on svelte is an error"
    );
    let stderr = String::from_utf8_lossy(&parse.stderr);
    assert!(
        stderr.contains("--source-type is only supported for typescript"),
        "parse: should name the restriction: {stderr}"
    );

    let format = tsv(&[
        "format",
        "--content",
        "a {}",
        "--parser",
        "css",
        "--source-type",
        "module",
    ]);
    assert_eq!(
        format.status.code(),
        Some(2),
        "format: --source-type on css is an error"
    );
    let stderr = String::from_utf8_lossy(&format.stderr);
    assert!(
        stderr.contains("--source-type is only supported for typescript"),
        "format: should name the restriction: {stderr}"
    );

    // A path's extension settles the parser ahead of the read, so the refusal does not
    // turn on whether the file exists: a missing `.css` names the flag, not the file.
    let missing = tsv(&["parse", "definitely_missing.css", "--source-type", "script"]);
    assert_eq!(missing.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(
        stderr.contains("--source-type is only supported for typescript"),
        "parse: the flag is graded before the read: {stderr}"
    );

    // The value is still validated first, whatever the language.
    let bad = tsv(&[
        "parse",
        "--content",
        "a {}",
        "--parser",
        "css",
        "--source-type",
        "commonjs",
    ]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("invalid --source-type"),
        "an invalid value is reported as such"
    );
}

/// An empty input is its own fixed point on every route: `--content ''` prints nothing
/// (no newline is appended to nothing), `--check` reads it as clean, an empty file in
/// path mode is unchanged and left alone, and `parse` emits the empty program.
#[test]
fn test_empty_input_is_its_own_fixed_point() {
    for parser in ["typescript", "css", "svelte"] {
        let output = tsv(&["format", "--content", "", "--parser", parser]);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{parser}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stdout.is_empty(),
            "{parser}: stdout {:?}",
            String::from_utf8_lossy(&output.stdout)
        );
        let check = tsv(&["format", "--check", "--content", "", "--parser", parser]);
        assert_eq!(check.status.code(), Some(0), "{parser}: --check");
    }

    let dir = temp_dir("empty_input");
    let names = ["a.ts", "b.css", "c.svelte"];
    for name in names {
        fs::write(dir.join(name), "").unwrap();
    }
    let output = tsv(&["format", dir.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    assert!(
        output.stdout.is_empty(),
        "nothing changed: {:?}",
        output.stdout
    );
    assert!(
        stderr.contains("0 formatted, 3 unchanged"),
        "stderr: {stderr}"
    );
    for name in names {
        assert_eq!(
            fs::read(dir.join(name)).unwrap(),
            b"",
            "{name} is left empty"
        );
    }

    let parsed = tsv(&["parse", "--content", "", "--parser", "typescript"]);
    assert_eq!(parsed.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&parsed.stdout).contains(r#""body":[]"#),
        "the empty program: {}",
        String::from_utf8_lossy(&parsed.stdout)
    );
}

/// `format` folds `<CR><LF>` to `<LF>` ahead of the parse on every route (each language
/// crate's `format` and `Formatter`), so its output is LF-only in every language — which
/// makes a file whose only difference from its formatted form is the line terminator a
/// *change*: `--check` exits 1 on it and a write rewrites it. `parse` takes the author's
/// bytes as they are: its offsets count each `<CR>`.
#[test]
fn test_format_folds_crlf_to_lf_on_every_route_and_parse_keeps_it() {
    const CRLF_TS: &str = "const a = 1;\r\nconst b = 2;\r\n";
    const LF_TS: &str = "const a = 1;\nconst b = 2;\n";
    for (parser, crlf, lf) in [
        ("typescript", CRLF_TS, LF_TS),
        ("css", "a {\r\n\tb: c;\r\n}\r\n", "a {\n\tb: c;\n}\n"),
        (
            "svelte",
            "<div>a</div>\r\n<p>b</p>\r\n",
            "<div>a</div>\n<p>b</p>\n",
        ),
    ] {
        let content = tsv(&["format", "--content", crlf, "--parser", parser]);
        assert_eq!(
            content.status.code(),
            Some(0),
            "{parser}: {}",
            String::from_utf8_lossy(&content.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&content.stdout),
            lf,
            "{parser}: --content"
        );
        let stdin = tsv_stdin(&["format", "--stdin", "--parser", parser], crlf);
        assert_eq!(
            String::from_utf8_lossy(&stdin.stdout),
            lf,
            "{parser}: --stdin"
        );
        // a CRLF source is not its own fixed point
        let check = tsv(&["format", "--check", "--content", crlf, "--parser", parser]);
        assert_eq!(check.status.code(), Some(1), "{parser}: --check");
    }

    let dir = temp_dir("crlf");
    fs::write(dir.join("a.ts"), CRLF_TS).unwrap();
    let check = tsv(&["format", "--check", dir.to_str().unwrap()]);
    assert_eq!(check.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&check.stdout).contains("a.ts"),
        "the terminator alone is a change: {}",
        String::from_utf8_lossy(&check.stdout)
    );
    let written = tsv(&["format", dir.to_str().unwrap()]);
    assert_eq!(written.status.code(), Some(0));
    assert_eq!(fs::read_to_string(dir.join("a.ts")).unwrap(), LF_TS);
    let again = tsv(&["format", "--check", dir.to_str().unwrap()]);
    assert_eq!(
        again.status.code(),
        Some(0),
        "a second run has nothing left"
    );

    let parsed = tsv(&["parse", "--content", CRLF_TS, "--parser", "typescript"]);
    assert_eq!(parsed.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&parsed.stdout)
            .starts_with(r#"{"type":"Program","start":0,"end":28,"#),
        "parse counts the CRs: {}",
        String::from_utf8_lossy(&parsed.stdout)
    );
}

/// A parse error is reported in the FILE's coordinates by `format`, whose parse reads the
/// CR-folded text: its `line:col` and excerpt are the ones `tsv parse` prints for the same
/// file, and the message is `parse`'s, behind the per-file prefix the format run puts on it
/// (`parse` prints its own prefix instead). A Svelte file with a lone CR is the input that
/// tells the two texts apart — the fold turns the CR into a line break a Svelte document
/// does not count, so the folded text puts the error a line lower.
#[test]
fn test_format_reports_a_parse_error_in_the_files_own_coordinates() {
    let dir = temp_dir("crlf_parse_error");
    let file = dir.join("a.svelte");
    let source = "<p>a\rb</p>\n{a +}";
    fs::write(&file, source).unwrap();
    let path = file.to_str().unwrap();

    let formatted = tsv(&["format", path]);
    let format_stderr = String::from_utf8_lossy(&formatted.stderr);
    assert_eq!(formatted.status.code(), Some(2), "{format_stderr}");
    assert!(
        format_stderr.contains("\n2:5 {a +}\n"),
        "the file's own line and column: {format_stderr}"
    );

    let parsed = tsv(&["parse", path]);
    let parse_stderr = String::from_utf8_lossy(&parsed.stderr);
    assert_eq!(parsed.status.code(), Some(1), "{parse_stderr}");
    let message = parse_stderr
        .strip_prefix("Parse error: ")
        .unwrap_or_else(|| panic!("parse's prefix: {parse_stderr}"));
    let (_, after_path) = format_stderr
        .split_once(&format!("{path}: "))
        .unwrap_or_else(|| panic!("format names the file: {format_stderr}"));
    assert!(
        after_path.starts_with(message),
        "format's message is parse's:\n{after_path}\nvs\n{message}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), source);
}

/// A lone CR inside a Svelte in-tag `//` comment is refused rather than folded: Svelte ends
/// that comment at `\n` alone, so the fold would end it early and print the rest of its line
/// as markup — here a real `class` attribute on a `div` the author's bytes give none
/// (`tsv_svelte::__private::parse_folded`). The refusal is a format error on every input arm (exit
/// 2, nothing written), while `parse` accepts the same bytes — so a single input prints it after
/// `Error: `, never `Parse error: ` (`cli::out::exit_with_parse_error`).
#[test]
fn test_format_refuses_a_lone_cr_in_an_in_tag_line_comment() {
    const SOURCE: &str = "<div // c\rclass=\"x\"\n>hi</div>\n";
    const REFUSAL: &str = "Lone carriage return inside a '//' comment in a tag";

    let content = tsv(&["format", "--content", SOURCE, "--parser", "svelte"]);
    let stderr = String::from_utf8_lossy(&content.stderr);
    assert_eq!(content.status.code(), Some(2), "{stderr}");
    assert!(content.stdout.is_empty(), "nothing is printed: {stderr}");
    // no parse error: the bytes parse
    assert!(stderr.starts_with(&format!("Error: {REFUSAL}")), "{stderr}");
    assert!(
        stderr.contains("\n1:10 <div // c\n"),
        "the CR's point: {stderr}"
    );

    let check = tsv(&[
        "format",
        "--check",
        "--content",
        SOURCE,
        "--parser",
        "svelte",
    ]);
    assert_eq!(check.status.code(), Some(2), "a refusal is no would-change");

    let dir = temp_dir("lone_cr_tag_comment");
    let file = dir.join("a.svelte");
    fs::write(&file, SOURCE).unwrap();
    let path = file.to_str().unwrap();
    let formatted = tsv(&["format", path]);
    let stderr = String::from_utf8_lossy(&formatted.stderr);
    assert_eq!(formatted.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains(&format!("{path}: {REFUSAL}")), "{stderr}");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        SOURCE,
        "the file is left alone"
    );

    let parsed = tsv(&["parse", "--content", SOURCE, "--parser", "svelte"]);
    assert_eq!(parsed.status.code(), Some(0), "the bytes are valid Svelte");
    assert!(
        String::from_utf8_lossy(&parsed.stdout).contains(r#""attributes":[]"#),
        "the author's div has no attributes: {}",
        String::from_utf8_lossy(&parsed.stdout)
    );
}

/// Reading is strict UTF-8 on every input arm, each with its own message: `--stdin`
/// refuses the stream (exit 2, a read error, in both commands), and `parse <file>`
/// refuses the file the way `format <file>`
/// does (`test_format_invalid_utf8_file_is_reported_and_left_alone`). Nothing is
/// repaired with U+FFFD and parsed anyway.
#[test]
fn test_invalid_utf8_on_stdin_and_a_parsed_file_is_refused() {
    use std::io::Write;
    use std::process::Stdio;
    const BAD: &[u8] = b"const a = '\xff';\n";

    for (args, code) in [
        (["format", "--stdin", "--parser", "typescript"], 2),
        (["parse", "--stdin", "--parser", "typescript"], 2),
    ] {
        let mut child = Command::new(built_tsv())
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn tsv");
        child
            .stdin
            .take()
            .expect("child stdin")
            .write_all(BAD)
            .expect("write stdin");
        let output = child.wait_with_output().expect("wait");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(code), "{args:?}: {stderr}");
        assert!(
            stderr.contains("Error: Error reading from stdin: stream did not contain valid UTF-8"),
            "{args:?}: {stderr}"
        );
        assert!(output.stdout.is_empty(), "{args:?}: nothing is parsed");
    }

    let dir = temp_dir("invalid_utf8_parse");
    fs::write(dir.join("bad.ts"), BAD).unwrap();
    let parsed = tsv(&["parse", dir.join("bad.ts").to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&parsed.stderr);
    assert_eq!(parsed.status.code(), Some(2), "stderr: {stderr}");
    assert!(
        stderr.contains("Error: Error reading file ")
            && stderr.contains("bad.ts: stream did not contain valid UTF-8"),
        "stderr: {stderr}"
    );
    assert!(parsed.stdout.is_empty());
}
