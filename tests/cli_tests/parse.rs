//! `tsv parse`: the content, stdin and file input arms, `--pretty`, `--locations`,
//! the `--source-type` and `--dialect` axes, parser selection and the argument refusals.

use std::fs;

use crate::common::{temp_dir, tsv, tsv_stdin};

#[test]
fn test_parse_command_with_content() {
    let output = tsv(&[
        "parse",
        "--content",
        "const x = 42;",
        "--parser",
        "typescript",
    ]);

    assert!(output.status.success(), "Parse command should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(r#""type":"Program"#),
        "Should output AST JSON"
    );
    assert!(stdout.contains(r#""type":"VariableDeclaration"#));
}

#[test]
fn test_parse_command_with_pretty() {
    let output = tsv(&[
        "parse",
        "--content",
        "const x = 42;",
        "--parser",
        "typescript",
        "--pretty",
    ]);

    assert!(output.status.success(), "Parse command should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Pretty output is tab-indented (the whole point of the pretty path).
    assert!(
        stdout.contains("\n\t"),
        "Pretty output should be tab-indented: {stdout}"
    );

    // The compact form of the same input must NOT be tab-indented.
    let compact = tsv(&[
        "parse",
        "--content",
        "const x = 42;",
        "--parser",
        "typescript",
    ]);
    assert!(
        !String::from_utf8_lossy(&compact.stdout).contains("\n\t"),
        "Compact output should not be tab-indented"
    );
}

#[test]
fn test_parse_default_is_span_only_and_locations_adds_loc() {
    // The default wire is span-only: `start`/`end` offsets, no `loc`. `--locations`
    // adds the per-node `loc` object (the Rust emitter) and keeps the offsets.
    let span = tsv(&[
        "parse",
        "--content",
        "const x = 42;",
        "--parser",
        "typescript",
    ]);
    let located = tsv(&[
        "parse",
        "--content",
        "const x = 42;",
        "--parser",
        "typescript",
        "--locations",
    ]);
    assert!(span.status.success() && located.status.success());
    let span_out = String::from_utf8_lossy(&span.stdout);
    let located_out = String::from_utf8_lossy(&located.stdout);
    assert!(
        !span_out.contains(r#""loc""#),
        "the default wire must not carry a loc key: {span_out}"
    );
    assert!(
        span_out.contains(r#""start":0"#) && span_out.contains(r#""type":"Program"#),
        "the default wire keeps offsets + payload: {span_out}"
    );
    assert!(
        located_out.contains(r#""loc":{"#) && located_out.contains(r#""start":0"#),
        "--locations carries loc beside the offsets: {located_out}"
    );
}

#[test]
fn test_parse_pretty_has_no_depth_ceiling_of_its_own() {
    // `--pretty` re-indents the compact bytes rather than reading them back through
    // a `serde_json::Value`, whose default recursion limit refused ~60 nested arrays
    // the compact route had just emitted. 250 levels is well past that limit and just
    // inside the parser's depth limit (`tsv_lang::NESTING_LIMIT`).
    let n = 250;
    let source = format!("const x = {}{};", "[".repeat(n), "]".repeat(n));
    let output = tsv(&[
        "parse",
        "--content",
        &source,
        "--parser",
        "typescript",
        "--pretty",
    ]);
    assert!(
        output.status.success(),
        "deep pretty parse should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\n\t"), "pretty output is tab-indented");
    assert_eq!(
        stdout.matches("\"type\": \"ArrayExpression\"").count(),
        n,
        "every nesting level reaches the output"
    );
}

#[test]
fn test_parse_pretty_locations_reindents_the_loc_wire() {
    // `--pretty --locations` rides the re-indent-the-bytes pretty path over the loc
    // wire — assert it's tab-indented AND loc-bearing (the only place the two combine).
    let output = tsv(&[
        "parse",
        "--content",
        "const x = 42;",
        "--parser",
        "typescript",
        "--pretty",
        "--locations",
    ]);
    assert!(output.status.success(), "pretty --locations should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\n\t"),
        "pretty output is tab-indented: {stdout}"
    );
    assert!(
        stdout.contains(r#""loc": {"#),
        "loc key in pretty output: {stdout}"
    );
}

#[test]
fn test_parse_svelte_name_loc_rides_locations() {
    // Svelte's element/attribute/directive `name_loc` is a location field too: absent
    // from the default wire, present under `--locations`.
    let span = tsv(&["parse", "--content", "<div>x</div>", "--parser", "svelte"]);
    let located = tsv(&[
        "parse",
        "--content",
        "<div>x</div>",
        "--parser",
        "svelte",
        "--locations",
    ]);
    let span_out = String::from_utf8_lossy(&span.stdout);
    let located_out = String::from_utf8_lossy(&located.stdout);
    assert!(
        !span_out.contains(r#""name_loc""#) && !span_out.contains(r#""loc""#),
        "the default Svelte wire carries neither name_loc nor loc: {span_out}"
    );
    assert!(
        located_out.contains(r#""name_loc""#) && located_out.contains(r#""loc":{"#),
        "--locations Svelte wire carries name_loc and loc: {located_out}"
    );
}

#[test]
fn test_parse_css_loc_rides_locations() {
    // `parseCss` emits no `loc`, but tsv's CSS `--locations` wire carries one on every
    // node like the other two languages; the default wire carries none.
    let span = tsv(&["parse", "--content", "a { color: red }", "--parser", "css"]);
    let located = tsv(&[
        "parse",
        "--content",
        "a { color: red }",
        "--parser",
        "css",
        "--locations",
    ]);
    let span_out = String::from_utf8_lossy(&span.stdout);
    let located_out = String::from_utf8_lossy(&located.stdout);
    assert!(
        !span_out.contains(r#""loc""#),
        "the default CSS wire carries no loc: {span_out}"
    );
    assert!(
        located_out.contains(r#""loc":{"#),
        "--locations CSS wire carries loc: {located_out}"
    );
}

#[test]
fn test_parse_locations_composes_with_source_type_script() {
    // `--source-type` drives the parser, `--locations` the writer — orthogonal, so the
    // two combine (the `sourceType` still follows the goal; `loc` is emitted).
    let output = tsv(&[
        "parse",
        "--content",
        "var await = 1;",
        "--parser",
        "typescript",
        "--source-type",
        "script",
        "--locations",
    ]);
    assert!(
        output.status.success(),
        "source type + --locations should succeed"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(r#""sourceType":"script""#),
        "sourceType follows the goal: {stdout}"
    );
    assert!(
        stdout.contains(r#""loc":{"#),
        "--locations still emits loc: {stdout}"
    );
}

#[test]
fn test_parse_source_type_script_accepts_await_identifier() {
    // At Script goal, `await` is an ordinary identifier (`var await = 1`), and the
    // public AST's `sourceType` follows the goal.
    let output = tsv(&[
        "parse",
        "--content",
        "var await = 1;",
        "--parser",
        "typescript",
        "--source-type",
        "script",
    ]);

    assert!(output.status.success(), "Script-goal parse should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(r#""sourceType":"script""#),
        "Program sourceType should follow the goal: {stdout}"
    );
}

#[test]
fn test_parse_source_type_module_rejects_await_identifier() {
    // The same source is rejected at Module goal — `await` is reserved there.
    let output = tsv(&[
        "parse",
        "--content",
        "var await = 1;",
        "--parser",
        "typescript",
        "--source-type",
        "module",
    ]);

    assert_eq!(
        output.status.code(),
        Some(1),
        "Module-goal `var await` should be rejected"
    );
}

#[test]
fn test_parse_source_type_defaults_to_module() {
    // No `--source-type` flag → Module (rejects `var await`), matching the explicit case.
    let output = tsv(&[
        "parse",
        "--content",
        "var await = 1;",
        "--parser",
        "typescript",
    ]);

    assert_eq!(
        output.status.code(),
        Some(1),
        "Default goal should be Module"
    );
}

#[test]
fn test_parse_source_type_invalid_value() {
    let output = tsv(&[
        "parse",
        "--content",
        "x;",
        "--parser",
        "typescript",
        "--source-type",
        "bogus",
    ]);

    // a usage error exits 2, as in every command; 1 is the verdict that the input does
    // not parse (`test_parse_invalid_syntax`)
    assert_eq!(
        output.status.code(),
        Some(2),
        "Invalid --source-type should exit 2 for parse"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("invalid --source-type"),
        "Should report invalid --source-type: {stderr}"
    );
}

#[test]
fn test_parse_invalid_syntax() {
    let output = tsv(&["parse", "--content", "const x = ", "--parser", "typescript"]);

    // parse exits 1 on a parse error, its one verdict (format and strip spend 1 on their
    // own verdicts and report a parse error as 2).
    assert_eq!(
        output.status.code(),
        Some(1),
        "Invalid syntax should exit 1"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Parse error") || stderr.contains("error"),
        "Should report parse error"
    );
}

/// `parse` splits a verdict from trouble, as `grep` does: 1 only when the input does not
/// parse, 2 when the command could not run — a malformed command line (argh's refusal,
/// the code every command gives it) or an argument the command refuses itself.
#[test]
fn test_parse_exit_codes_split_a_failed_parse_from_trouble() {
    let failed = tsv(&["parse", "--content", "const = ;", "--parser", "ts"]);
    assert_eq!(failed.status.code(), Some(1), "the input does not parse");
    let rows: &[&[&str]] = &[
        &["parse", "a.ts", "b.ts"],
        &["parse", "--bogus", "--content", "x", "--parser", "ts"],
        &["parse", "--content"],
        &[
            "parse",
            "--content",
            "x",
            "--content",
            "y",
            "--parser",
            "ts",
        ],
        &["parse", "--content", "x", "--parser", "bogus"],
        &["parse", "--version"],
        &[
            "parse",
            "--content",
            "x",
            "--parser",
            "ts",
            "--source-type",
            "bogus",
        ],
    ];
    for &args in rows {
        let output = tsv(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(output.stdout.is_empty(), "{args:?}: nothing parsed");
    }
}

#[test]
fn test_parse_missing_parser() {
    let output = tsv(&["parse", "--content", "<div>test</div>"]);

    // Missing --parser is a usage error → exit 2.
    assert_eq!(
        output.status.code(),
        Some(2),
        "Parse without --parser should exit 2"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--parser") || stderr.contains("Error"),
        "Should report missing parser option"
    );
}

/// `parse` reads one file: a directory is refused by name, ahead of the extension check
/// and of a `--parser` override, rather than read and reported as a file that could not
/// be read.
#[test]
fn test_parse_refuses_a_directory_by_name() {
    let dir = temp_dir("parse_directory");
    fs::create_dir_all(dir.join("src.ts")).unwrap();
    let path = dir.join("src.ts");
    let path = path.to_str().unwrap();
    let expected = format!("Error: {path}: is a directory (one file is expected)\n");
    for args in [
        vec!["parse", path],
        vec!["parse", "--parser", "typescript", path],
        vec!["parse", "--pretty", path],
    ] {
        let output = tsv(&args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            expected,
            "{args:?}"
        );
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

/// `parse <file>` takes the same extension check as `format <file>`, and the same
/// message: the dispatch behind a path has no unknown arm, so without it a `.md` is
/// parsed as TypeScript and the user reads a syntax error about their prose. An
/// explicit `--parser` is the override — the caller named the grammar, so the name of
/// the file no longer decides.
#[test]
fn test_parse_file_rejects_unsupported_extension_unless_parser_is_named() {
    let dir = temp_dir("parse_unsupported_extension");
    let md = dir.join("notes.md");
    fs::write(&md, "x = 1\n").unwrap();

    let output = tsv(&["parse", md.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2), "a usage error");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unsupported file extension") && stderr.contains(".svelte"),
        "stderr: {stderr}"
    );
    assert!(output.stdout.is_empty(), "nothing parsed");

    let output = tsv(&["parse", md.to_str().unwrap(), "--parser", "typescript"]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "--parser overrides the extension"
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).starts_with(r#"{"type":"Program""#),
        "the named grammar parsed the file"
    );
}

#[test]
fn test_parse_file_autodetects_parser() {
    let dir = temp_dir("parse_autodetect");
    let cases: [(&str, &str, &str); 3] = [
        ("a.ts", "const x = 1;\n", r#""type":"Program"#),
        ("b.svelte", "<div>x</div>\n", r#""type":"Root"#),
        ("c.css", "a {\n\tcolor: red;\n}\n", r#""type":"StyleSheet"#),
    ];
    for (name, src, marker) in cases {
        let file = dir.join(name);
        fs::write(&file, src).unwrap();
        // No --parser: the parser is auto-detected from the extension.
        let output = tsv(&["parse", file.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(0), "{name} should parse");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains(marker),
            "{name}: missing {marker} in {stdout}"
        );
    }
}

#[test]
fn test_parse_stdin() {
    let output = tsv_stdin(
        &["parse", "--stdin", "--parser", "typescript"],
        "const x = 1;\n",
    );
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(r#""type":"Program"#),
        "stdin parse should emit an AST: {stdout}"
    );
}

#[test]
fn test_parser_ts_alias() {
    // `ts` is an accepted alias for `typescript`.
    let output = tsv(&["parse", "--content", "const x = 1;", "--parser", "ts"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&output.stdout).contains(r#""type":"Program"#),
        "`--parser ts` should parse as TypeScript"
    );
}

/// A depth refusal is located like a syntax error, so a single input prints it after
/// `Parse error: ` with its whole frame (`ErrorKind::TooDeep`, read by
/// `cli::out::exit_with_parse_error`), never after the `Error: ` of a refusal.
#[test]
fn test_parse_depth_refusal_prints_as_a_parse_error() {
    let source = format!("x = {}a{};", "(".repeat(400), ")".repeat(400));
    let output = tsv(&["parse", "--content", &source, "--parser", "typescript"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("Parse error: Nesting exceeds tsv's depth limit of 256 wire levels\n1:"),
        "{stderr}"
    );
    assert!(stderr.trim_end().ends_with("^ here"), "{stderr}");
}

#[test]
fn test_parse_path_extension_settles_the_dialect() {
    // `f(a < b, c > (d))` passes two arguments in JS and one in TypeScript.
    let dir = temp_dir("parse_path_dialect");
    let source = "f(a < b, c > (d));\n";
    let arguments = |args: &[&str]| {
        let output = tsv(args);
        assert!(output.status.success(), "{args:?}");
        let ast: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
        ast["body"][0]["expression"]["arguments"]
            .as_array()
            .map(Vec::len)
    };
    for (name, expected) in [
        ("a.js", 2),
        ("a.mjs", 2),
        ("a.cjs", 2),
        ("a.svelte.js", 2),
        ("b.JS", 2),
        ("a.ts", 1),
        ("a.mts", 1),
        ("a.cts", 1),
        ("a.svelte.ts", 1),
        ("b.TS", 1),
    ] {
        let file = dir.join(name);
        fs::write(&file, source).expect("write temp file");
        let path = file.to_str().expect("utf8 path");
        assert_eq!(arguments(&["parse", path]), Some(expected), "{name}");
        // `--parser typescript` names the JS/TS family, and the extension the language in it
        assert_eq!(
            arguments(&["parse", path, "--parser", "typescript"]),
            Some(expected),
            "{name} with --parser"
        );
        assert_eq!(
            arguments(&["parse", path, "--source-type", "script"]),
            Some(expected),
            "{name} as a script"
        );
        // `--dialect` wins over the extension, beside `--parser` too
        for (dialect, named) in [("js", 2), ("ts", 1)] {
            assert_eq!(
                arguments(&["parse", path, "--dialect", dialect]),
                Some(named),
                "{name} as {dialect}"
            );
            assert_eq!(
                arguments(&["parse", path, "--dialect", dialect, "--parser", "ts"]),
                Some(named),
                "{name} as {dialect} with --parser"
            );
        }
    }
    // an extension that is neither is read as `--parser` says
    let file = dir.join("a.txt");
    fs::write(&file, source).expect("write temp file");
    let path = file.to_str().expect("utf8 path");
    assert_eq!(
        arguments(&["parse", path, "--parser", "typescript"]),
        Some(1)
    );
    assert_eq!(
        arguments(&["parse", "--content", source, "--parser", "typescript"]),
        Some(1)
    );
    assert_eq!(
        arguments(&[
            "parse",
            "--content",
            source,
            "--parser",
            "ts",
            "--dialect",
            "js"
        ]),
        Some(2)
    );
}
