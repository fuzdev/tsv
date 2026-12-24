pub mod commands;
pub mod discover;
pub mod input;
pub mod out;
mod pool;
pub mod stack;

use argh::FromArgs;
use commands::{format::FormatCommand, parse::ParseCommand, strip::StripCommand};

/// tsv — formatter and parser for Svelte, TypeScript, and CSS, and a TypeScript type stripper.
///
/// The help `tsv --help` prints is `help/top.txt` ([`help_text`]), not argh's rendering of
/// these doc comments.
#[derive(FromArgs, Debug)]
pub struct TopLevel {
    /// print the tsv version
    #[argh(switch)]
    pub version: bool,

    #[argh(subcommand)]
    pub nested: Subcommand,
}

/// The one argv `tsv` answers without argh: a bare `--version` (repeated or not — argh
/// counts a repeated switch, and so does the JS mirror's transcription of it).
///
/// The switch is declared on [`TopLevel`] so argh parses it, but argh would refuse
/// the bare form for its missing subcommand — and making the subcommand optional to admit
/// it meant restating argh's own required-subcommand error by hand for a bare `tsv`.
/// `main` answers this shape itself; every other argv, `--version` beside a subcommand
/// included, goes to argh and then [`TopLevel::run`].
pub fn is_bare_version(args: &[&str]) -> bool {
    !args.is_empty() && args.iter().all(|arg| *arg == "--version")
}

/// The help `tsv` prints, one hand-written text per command in the crate's `help/`
/// directory — the one source of both `tsv` bins' help: the JS mirror
/// (`crates/tsv_wasm/npm/cli.js`) carries the same bytes in a region generated from these
/// files, which `tests/cli_tests` holds fresh (`npm run help:update` rewrites it). Written
/// by hand rather than rendered by argh, so it can say what argh cannot: that the inputs
/// are exclusive, the `ts` alias, the exit codes in one place per command.
const TOP_HELP: &str = include_str!("../../help/top.txt");
const FORMAT_HELP: &str = include_str!("../../help/format.txt");
const PARSE_HELP: &str = include_str!("../../help/parse.txt");
const STRIP_HELP: &str = include_str!("../../help/strip.txt");

/// The help text for an argv argh answered with help (its early exit with an `Ok`
/// status): argh decides WHETHER help was asked — `--help` or `help` anywhere its
/// grammar reads one, which `cli.js` transcribes word for word — and this decides only
/// WHICH text, by the subcommand the argv names. At the top level every word that is not
/// a flag is tried as a subcommand first and no option takes a value, so the first word
/// naming one is the subcommand argh descended into; an argv naming none asked for the
/// top-level help.
pub fn help_text(args: &[&str]) -> &'static str {
    args.iter()
        .find_map(|arg| match *arg {
            "format" => Some(FORMAT_HELP),
            "parse" => Some(PARSE_HELP),
            "strip" => Some(STRIP_HELP),
            _ => None,
        })
        .unwrap_or(TOP_HELP)
}

/// What a bare `--version` prints: `tsv <version>`, the workspace version.
pub fn version_line() -> String {
    format!("tsv {}", env!("CARGO_PKG_VERSION"))
}

#[derive(FromArgs, Debug)]
#[argh(subcommand)]
pub enum Subcommand {
    Parse(ParseCommand),
    Format(FormatCommand),
    Strip(StripCommand),
}

impl TopLevel {
    pub fn run(self) {
        // The bare switch never reaches here (`is_bare_version`), so a set switch means
        // a subcommand stands beside it — the one argv shape argh accepts that means two
        // things at once, refused rather than silently dropping either
        if self.version {
            out::exit_with_error(
                2,
                "Error: --version cannot be combined with a subcommand\n\nRun tsv --help for more information.",
            );
        }
        match self.nested {
            Subcommand::Parse(c) => c.run(),
            Subcommand::Format(c) => c.run(),
            Subcommand::Strip(c) => c.run(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Subcommand, help_text};
    use argh::SubCommands;
    use std::fs;
    use std::path::Path;

    /// Each command argh knows has an arm in [`help_text`], and prints its own
    /// `help/<command>.txt`: without an arm, `tsv <command> --help` prints the top-level help.
    #[test]
    fn every_command_prints_its_own_help() {
        for command in Subcommand::COMMANDS {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("help")
                .join(format!("{}.txt", command.name));
            let file = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("`{}` has no help file: {e}", command.name));
            assert_eq!(
                help_text(&[command.name]),
                file,
                "`tsv {0} --help` prints help/{0}.txt",
                command.name
            );
        }
    }
}
