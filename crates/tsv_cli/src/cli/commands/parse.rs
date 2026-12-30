use crate::cli::input::{InputArgs, ParserType, ReadingFlags, ResolvedInput, SourceReading};
use crate::cli::out::{exit_with_error, exit_with_parse_error, write_stdout};
use crate::json_utils::indent_json_with_tabs;
use argh::FromArgs;

/// Parse source code into AST JSON.
///
/// Exit codes: 0 parsed, 1 the input does not parse, 2 a usage or read error.
///
/// The help `tsv parse --help` prints is `help/parse.txt` (`cli::help_text`), not these
/// doc comments: argh requires a description on every field, but never prints one here.
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "parse")]
pub struct ParseCommand {
    /// pretty-print JSON output
    #[argh(switch)]
    pretty: bool,

    /// content to parse
    #[argh(option)]
    content: Option<String>,

    /// read from stdin
    #[argh(switch)]
    stdin: bool,

    /// parser type
    #[argh(option)]
    parser: Option<ParserType>,

    /// parse goal for TypeScript (unset: module)
    #[argh(option)]
    source_type: Option<String>,

    /// language to read a TypeScript or JS source in (unset: the extension's, else ts)
    #[argh(option)]
    dialect: Option<String>,

    /// emit per-node `loc` beside the offsets (the default wire is span-only)
    #[argh(switch)]
    locations: bool,

    /// file path
    #[argh(positional)]
    file: Option<String>,
}

impl ParseCommand {
    pub fn run(self) {
        let ResolvedInput { input, reading } = InputArgs {
            content: self.content,
            stdin: self.stdin,
            parser: self.parser,
            file: self.file,
        }
        .resolve_with_flags(ReadingFlags {
            source_type: self.source_type.as_deref(),
            dialect: self.dialect.as_deref(),
        })
        // an argument the command refuses, or an input it cannot read, is trouble running
        // it (2, the code `format` and `strip` give theirs); 1 is the verdict on the input
        .unwrap_or_else(|e| exit_with_error(2, format_args!("Error: {e}")));

        let json = parse_to_json(input.content(), self.pretty, reading, self.locations)
            // the input does not parse: a syntax error, a depth refusal, the size cap
            .unwrap_or_else(|e| exit_with_parse_error(1, &e));
        // The wire bytes are UTF-8 by construction; writing them directly skips the
        // O(output) validation a `String` round trip would pay on JSON several times
        // the source's size. The newline is a second write rather than a `push` onto the same
        // buffer: the writer sizes its `Vec` from an estimate
        // (`estimated_json_capacity`), so a wire that lands exactly on its capacity
        // would pay a realloc and a full copy of the output for one byte — and two
        // writes cost the same syscalls either way.
        //
        // A consumer that closed the pipe stops the write without failing the run —
        // the rule `write_stdout` holds for every command: a closed reader is no parse
        // error.
        write_stdout(&json);
        write_stdout(b"\n");
    }
}

fn parse_to_json(
    source: &str,
    pretty: bool,
    reading: SourceReading,
    locations: bool,
) -> Result<Vec<u8>, tsv_lang::Error> {
    // Every output rides a byte writer — `convert_ast_json_bytes`
    // (the span-only wire, the default) or `convert_ast_json_bytes_with_locations` (the `loc`
    // wire, `--locations`) — with no intermediate tree, and no output UTF-8
    // validation a String would require: compact returns the bytes verbatim, and
    // `--pretty` re-indents them in one linear pass (`indent_json_with_tabs`)
    // rather than reading them back into a `serde_json::Value` — a read that
    // recursed per JSON level and, at serde_json's default recursion limit,
    // refused past ~60 nested arrays what the compact form of the same input
    // emitted fine. So the pretty route has no depth ceiling of its own; it stops
    // where the parser stops.
    // Every tree lives in the stores its parse returns; convert produces owned JSON, so
    // nothing borrowed escapes this function.

    // The goal and the dialect apply only to TypeScript and JS; svelte is always a module and
    // css has neither. An unnamed source type is `Module` here (`parse_as`'s reading of it):
    // the wire carries `Program.sourceType`, a claim about which grammar produced the AST, so
    // one settled goal has to produce it (`format`, which exposes neither the AST nor the
    // source type, reads the same absence as its fallback).
    let bytes = match reading.parser {
        ParserType::Svelte => {
            let ast = tsv_svelte::__private::parse(source)?;
            if locations {
                tsv_svelte::__private::convert_ast_json_bytes_with_locations(&ast, source)
            } else {
                tsv_svelte::__private::convert_ast_json_bytes(&ast, source)
            }
        }
        ParserType::Css => {
            let ast = tsv_css::__private::parse(source)?;
            if locations {
                tsv_css::__private::convert_ast_json_bytes_with_locations(&ast, source)
            } else {
                tsv_css::__private::convert_ast_json_bytes(&ast, source)
            }
        }
        ParserType::TypeScript => {
            let ast = tsv_ts::__private::parse_as(source, reading.reading)?;
            if locations {
                tsv_ts::__private::convert_ast_json_bytes_with_locations(&ast, source)
            } else {
                tsv_ts::__private::convert_ast_json_bytes(&ast, source)
            }
        }
    };
    // Either wire's pretty print rides the same bytes.
    Ok(if pretty {
        indent_json_with_tabs(&bytes)
    } else {
        bytes
    })
}
