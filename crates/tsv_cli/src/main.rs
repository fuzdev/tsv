// See `lib.rs`: the bin writes through `out_line!` / `err_line!` alone.
#![deny(clippy::print_stdout, clippy::print_stderr)]

use argh::FromArgs;
use tsv_cli::{err_line, out_line};

/// The command name argh prints in its error text (the help printed is tsv's own,
/// `cli::help_text`, which names `tsv` itself).
///
/// Pinned rather than derived from `argv[0]` (what `argh::from_env` does): the
/// binary is `tsv.exe` on Windows and is invoked through the npm loader's `tsv`
/// bin everywhere, so a derived name would print `tsv.exe` in an error on one
/// platform and disagree with the JS mirror, which spells the same contract as
/// `tsv` on every platform. Running a renamed copy of the
/// binary is how `tests/cli_tests/` holds this — the property is otherwise
/// only observable on Windows.
const CMD_NAME: &str = "tsv";

fn main() {
    // `argh::from_env` with the command name fixed — same early-exit contract:
    // help to stdout with exit 0, a parse error to stderr with exit 2 — a malformed
    // command line is a usage error, the code every command gives its own. argh decides
    // that help was asked; the text printed is tsv's own (`cli::help_text`), not argh's.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_else(|arg| {
            // spelled lossily, and quoted as every printed path is: this is the one
            // diagnostic whose name the caller could not have cleaned, so a control
            // character in it must not split the line
            err_line!(
                "Invalid utf8: {}",
                tsv_discover::quote_path_owned(arg.to_string_lossy().into_owned())
            );
            std::process::exit(2)
        });
    let arg_strs: Vec<&str> = args.iter().map(String::as_str).collect();

    // a bare `--version` is answered here — the subcommand argh requires is not one
    // (`cli::is_bare_version`)
    if tsv_cli::cli::is_bare_version(&arg_strs) {
        out_line!("{}", tsv_cli::cli::version_line());
        return;
    }
    let cmd =
        tsv_cli::cli::TopLevel::from_args(&[CMD_NAME], &arg_strs).unwrap_or_else(|early_exit| {
            std::process::exit(match early_exit.status {
                Ok(()) => {
                    tsv_cli::cli::out::write_stdout(tsv_cli::cli::help_text(&arg_strs).as_bytes());
                    0
                }
                Err(()) => {
                    err_line!(
                        "{}\nRun {CMD_NAME} --help for more information.",
                        early_exit.output
                    );
                    2
                }
            })
        });
    // Every subcommand runs on one explicitly sized stack — see `cli::stack`. Doing it
    // here rather than inside the recursive commands is what keeps the ceiling the
    // same for `parse` and for both of `format`'s routes.
    tsv_cli::cli::stack::run_on_sized_stack(move || cmd.run());
}
