use crate::cli::CliError;
use crate::json::to_json_with_tabs;
use crate::sidecar;
use argh::FromArgs;
use tsv_cli::cli::input::{Input, InputArgs, NamedParser, SourceReading};

/// Parse using canonical external parsers (Svelte, acorn-typescript, acorn for JS, parseCss).
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "canonical_parse")]
pub struct CanonicalParseCommand {
    /// content to parse (requires --parser)
    #[argh(option)]
    content: Option<String>,

    /// read from stdin (requires --parser)
    #[argh(switch)]
    stdin: bool,

    /// parser type: svelte | typescript | js | css
    #[argh(option)]
    parser: Option<NamedParser>,

    /// file path (parser auto-detected from extension)
    #[argh(positional)]
    file: Option<String>,
}

impl CanonicalParseCommand {
    pub(crate) fn run(self) -> Result<(), CliError> {
        let (input, reading) = super::resolve_input_or_fail(
            InputArgs {
                content: self.content,
                stdin: self.stdin,
                parser: self.parser,
                file: self.file,
            },
            CliError::Failed,
        )?;

        let rt = super::create_runtime();
        match rt.block_on(run(&input, reading)) {
            Ok(json) => {
                print!("{json}");
                Ok(())
            }
            Err(err) => {
                eprintln!("Error parsing: {err}");
                Err(CliError::Failed)
            }
        }
    }
}

async fn run(input: &Input, reading: SourceReading) -> Result<String, String> {
    let content = input.content();

    let ast = sidecar::parse_by_type(content, reading)
        .await
        .map_err(|e| super::describe_sidecar_error(&e))?;
    let json = to_json_with_tabs(&ast).map_err(|e| e.to_string())?;
    Ok(format!("{json}\n"))
}
