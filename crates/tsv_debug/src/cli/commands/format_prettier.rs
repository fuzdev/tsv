use crate::cli::CliError;
use crate::diff::{digit_width, expand_tabs};
use crate::sidecar::{PrettierParser, run_prettier};
use argh::FromArgs;
use tsv_cli::cli::input::{Input, InputArgs, NamedParser, SourceReading};
use tsv_lang::TAB_WIDTH;

/// Format code using prettier (with line width annotations by default).
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "format_prettier")]
pub struct FormatPrettierCommand {
    /// suppress line width annotations
    #[argh(switch)]
    no_line_widths: bool,

    /// content to format (requires --parser)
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

impl FormatPrettierCommand {
    pub(crate) fn run(self) -> Result<(), CliError> {
        let show_line_widths = !self.no_line_widths;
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
        rt.block_on(run(&input, reading, show_line_widths))
    }
}

async fn run(
    input: &Input,
    reading: SourceReading,
    show_line_widths: bool,
) -> Result<(), CliError> {
    let content = input.content();
    let parser = PrettierParser::for_reading(reading);

    match run_prettier(content, parser).await {
        Ok(formatted) => {
            if show_line_widths {
                print_with_line_widths(&formatted);
            } else {
                print!("{formatted}");
            }
            Ok(())
        }
        Err(err) => {
            eprintln!("Error formatting with prettier: {err}");
            Err(CliError::Failed)
        }
    }
}

/// Print content with line width annotations (right-aligned suffix, elide 0)
fn print_with_line_widths(content: &str) {
    // Expand tabs for consistent display
    let expanded_lines: Vec<String> = content.lines().map(|l| expand_tabs(l, TAB_WIDTH)).collect();
    let max_width = expanded_lines.iter().map(String::len).max().unwrap_or(0);
    let num_width = digit_width(max_width);

    for line in &expanded_lines {
        let width = line.len();
        if width == 0 {
            // Elide 0 for empty lines
            println!();
        } else {
            // Right-align width suffix with at least 2 spaces padding
            let padding = max_width.saturating_sub(width) + 2;
            println!("{line}{:padding$}{width:>num_width$}", "");
        }
    }
}
