//! `compile_parity` — the compile harness's parity bar between two compiled JS outputs: both
//! reprinted by `tsv_svelte_compile::canonicalize_js`, then `compare_canonical`, which
//! tolerates a comment-position difference and nothing else (`docs/compile_tooling.md`).
//!
//! With two paths, prints the verdict and, on a real difference, the canonical diff — the
//! triage view of one pair the swap check flags.
//!
//! ## `--stdin`: the swap check's grading side
//!
//! `benches/js/compile_via_tsv.ts` (`npm run compile:via-tsv`) compiles each component with
//! stock Svelte and with tsv's parse swapped in, and asks this process to grade the pairs whose
//! bytes differ: one NDJSON request per line on stdin, `{"left", "right"}` (stock's JS, the
//! swapped side's JS), answered by exactly one line on stdout, flushed before the next request
//! is read:
//!
//! - `{"parity": "exact"}` — the canonical reprints are byte-identical: the outputs differ
//!   only in what the canonicalizer erases (formatting, parens, intent-free spelling);
//! - `{"parity": "comment_position"}` — same code, same comment sequence, a comment placed
//!   elsewhere;
//! - `{"parity": "divergent", "left", "right"}` — a real code difference, with both
//!   canonical reprints for the caller's diff;
//! - `{"error"}` — a side does not canonicalize (its JS does not parse);
//! - `{"panic"}` — the canonicalizer or the comparison panicked. Each request runs under
//!   `catch_unwind` (the `corpus` profile unwinds), and a panic answers as a panic.
//!
//! A malformed request is a harness bug, not a verdict: it ends the process with an error
//! rather than answering.

use crate::cli::CliError;
use crate::diff::{DiffOptions, diff_to_string};
use argh::FromArgs;
use std::path::PathBuf;
use tsv_svelte_compile::{Parity, canonicalize_js, compare_canonical};

/// Grade two compiled JS outputs by the compile harness's parity bar, or answer pairs over
/// stdin (`--stdin`, the parse-swap check's grading side).
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "compile_parity")]
pub struct CompileParityCommand {
    /// answer NDJSON pair requests read from stdin instead of reading two files
    #[argh(switch)]
    pub stdin: bool,

    /// the two compiled JS files: the reference, then the one graded against it
    #[argh(positional)]
    pub paths: Vec<PathBuf>,
}

impl CompileParityCommand {
    /// Run the command.
    ///
    /// # Errors
    ///
    /// Returns [`CliError::Failed`] on a real difference, a file that can't be read or a side
    /// that does not canonicalize, a malformed `--stdin` request, or stdin / stdout failing.
    pub fn run(self) -> Result<(), CliError> {
        match (self.stdin, self.paths.as_slice()) {
            (true, []) => serve_requests(),
            (false, [left, right]) => compare_files(left, right),
            _ => {
                eprintln!("Error: compile_parity takes two file paths or --stdin");
                Err(CliError::Failed)
            }
        }
    }
}

fn compare_files(left: &std::path::Path, right: &std::path::Path) -> Result<(), CliError> {
    let read = |path: &std::path::Path| {
        std::fs::read_to_string(path).map_err(|e| {
            eprintln!("Error: reading {}: {e}", path.display());
            CliError::Failed
        })
    };
    let (left, right) = (read(left)?, read(right)?);
    match grade(&left, &right) {
        Ok(Graded::Parity(parity)) => {
            println!("compile_parity: {}", parity_name(parity));
            Ok(())
        }
        Ok(Graded::Divergent { left, right }) => {
            println!("compile_parity: divergent");
            print!(
                "{}",
                diff_to_string(&left, &right, &DiffOptions::compile_compare())
            );
            Err(CliError::Failed)
        }
        Err(e) => {
            eprintln!("Error: {e}");
            Err(CliError::Failed)
        }
    }
}

/// One pair's grade.
enum Graded {
    /// Exact or comment-position parity.
    Parity(Parity),
    /// A real difference, with both canonical reprints.
    Divergent { left: String, right: String },
}

/// Canonicalize both sides and compare them (module doc).
fn grade(left: &str, right: &str) -> Result<Graded, String> {
    let left = canonicalize_js(left).map_err(|e| format!("the left side: {e}"))?;
    let right = canonicalize_js(right).map_err(|e| format!("the right side: {e}"))?;
    Ok(match compare_canonical(&right, &left) {
        Parity::Divergent => Graded::Divergent { left, right },
        parity => Graded::Parity(parity),
    })
}

fn parity_name(parity: Parity) -> &'static str {
    match parity {
        Parity::Exact => "exact",
        Parity::CommentPosition => "comment_position",
        Parity::Divergent => "divergent",
    }
}

/// One `--stdin` request (module doc).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ParityRequest {
    left: String,
    right: String,
}

/// Answer pair requests until stdin closes (module doc §`--stdin`).
fn serve_requests() -> Result<(), CliError> {
    super::serve_ndjson("compile_parity", |request: &ParityRequest| {
        serde_json::to_vec(&answer(&request.left, &request.right)).map_err(|e| e.to_string())
    })
}

/// The reply for one pair (module doc §`--stdin`).
fn answer(left: &str, right: &str) -> serde_json::Value {
    match super::catch_request_panic(|| grade(left, right)) {
        Ok(Ok(Graded::Parity(parity))) => serde_json::json!({ "parity": parity_name(parity) }),
        Ok(Ok(Graded::Divergent { left, right })) => {
            serde_json::json!({ "parity": "divergent", "left": left, "right": right })
        }
        Ok(Err(error)) => serde_json::json!({ "error": error }),
        Err(message) => serde_json::json!({ "panic": message }),
    }
}

#[cfg(test)]
mod tests {
    use super::answer;

    #[test]
    fn identical_code_spelled_apart_is_exact() {
        let reply = answer("const a = (1);\n", "const a = 1;");
        assert_eq!(reply["parity"], "exact");
    }

    #[test]
    fn a_code_difference_is_divergent_with_both_reprints() {
        let reply = answer("const a = 1;\n", "const a = 2;\n");
        assert_eq!(reply["parity"], "divergent");
        assert!(reply["left"].as_str().is_some_and(|s| s.contains('1')));
        assert!(reply["right"].as_str().is_some_and(|s| s.contains('2')));
    }

    #[test]
    fn a_side_that_does_not_parse_is_an_error() {
        let reply = answer("const a = 1;\n", "const = ;\n");
        assert!(reply["error"].as_str().is_some_and(|s| s.contains("right")));
    }
}
