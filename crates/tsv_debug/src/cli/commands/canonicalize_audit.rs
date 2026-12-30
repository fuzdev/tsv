use crate::cli::CliError;
use argh::FromArgs;
use std::path::Path;
use tsv_svelte_compile::{CanonicalizeError, canonicalize_js};
use tsv_ts::Dialect;

use crate::audit::vacuity::check_graded_nonzero;

use super::profile::{is_ts_family, resolve_seed_files_named};

/// Audit the canonical reprint at corpus scale: idempotence + output validity +
/// comment losslessness.
///
/// Walks the given paths (default `tests/fixtures`) through the shared seed
/// resolution, keeps the TS/JS sources, and reprints each file twice: a JS file through
/// `canonicalize_js`, which reads JS as compiled output is, and a TS file
/// (`.ts` / `.mts` / `.cts`) through a TypeScript parse and the same printer. Buckets:
///
/// - **input-rejected** — the file doesn't parse as a strict module of its own
///   language (deliberately-invalid fixtures, script-goal JS). Informational skip.
/// - **NON-IDEMPOTENT** — canonicalize(canonicalize(x)) != canonicalize(x).
///   A canonicalizer bug (failure).
/// - **CORRUPT-OUTPUT** — the canonical reprint failed to reparse (the
///   canonicalizer's self-validation fired, or the second pass rejected the
///   first's output). A canonicalizer bug (failure).
/// - **COMMENT-LOSS** — the reprint dropped, merged, duplicated, or reordered a
///   comment. A canonicalizer bug (failure), and the one the other two buckets
///   are structurally blind to: a swallowed comment leaves valid JS *and* is
///   idempotent (once it's gone it stays gone, so pass 2 reproduces pass 1). The
///   canonical path routes comment classification through its own line-break
///   table precisely to prevent this; this bucket is what proves the routing is
///   still intact at corpus scale.
///
/// Pure Rust, no sidecar. Exits 1 on any failure. The `canonicalize:audit`
/// task gates this over `tests/fixtures` and `tests/fixtures_compile` in `npm run check`; point it at real
/// corpora on demand (`canonicalize_audit ../corpora/collections/zzz/src ../corpora/collections/gro/src`).
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "canonicalize_audit")]
pub struct CanonicalizeAuditCommand {
    /// emit a machine-readable JSON report
    #[argh(switch)]
    json: bool,

    /// directories or files to audit (default: tests/fixtures)
    #[argh(positional)]
    paths: Vec<String>,
}

/// The audit's aggregate outcome (also the `--json` shape).
#[derive(Default, serde::Serialize)]
struct AuditReport {
    files: usize,
    clean: usize,
    input_rejected: usize,
    read_error: usize,
    non_idempotent: Vec<String>,
    corrupt_output: Vec<CorruptEntry>,
    comment_loss: Vec<CommentLossEntry>,
}

#[derive(serde::Serialize)]
struct CorruptEntry {
    path: String,
    error: String,
}

#[derive(serde::Serialize)]
struct CommentLossEntry {
    path: String,
    detail: String,
}

impl CanonicalizeAuditCommand {
    pub(crate) fn run(self) -> Result<(), CliError> {
        // The canonicalizer reprints scripts, so `.svelte` / `.css` are out of subject
        // even though the shared walk finds them. An empty scan must not read as a
        // pass — the headline would print "0 files — 0 clean" and exit 0 — so
        // resolution fails loud on one.
        let files = resolve_seed_files_named(&self.paths, 0, "TS/JS sources", is_ts_family)?;

        let mut report = AuditReport {
            files: files.len(),
            ..AuditReport::default()
        };

        for file in &files {
            let Ok(source) = std::fs::read_to_string(file) else {
                // Unreadable (permissions, non-UTF-8): counted apart from a rejected input.
                report.read_error += 1;
                continue;
            };
            let language = Language::of(file);
            match language.canonicalize(&source) {
                Ok(once) => {
                    let mut clean = true;
                    match language.canonicalize(&once) {
                        Ok(twice) if twice == once => {}
                        Ok(_) => {
                            report.non_idempotent.push(display(file));
                            clean = false;
                        }
                        Err(e) => {
                            report.corrupt_output.push(CorruptEntry {
                                path: display(file),
                                error: e.to_string(),
                            });
                            clean = false;
                        }
                    }
                    // Independent of idempotence: a swallowed comment is idempotent.
                    if let Some(detail) = comment_loss(language, &source, &once) {
                        report.comment_loss.push(CommentLossEntry {
                            path: display(file),
                            detail,
                        });
                        clean = false;
                    }
                    if clean {
                        report.clean += 1;
                    }
                }
                // Self-validation catches corruption inside the first call.
                Err(CanonicalizeError::CorruptOutput(e)) => {
                    report.corrupt_output.push(CorruptEntry {
                        path: display(file),
                        error: format!("{e:#}"),
                    });
                }
                Err(CanonicalizeError::Parse(_)) => report.input_rejected += 1,
            }
        }

        let failures =
            report.non_idempotent.len() + report.corrupt_output.len() + report.comment_loss.len();

        if self.json {
            super::print_json_tabs(&report, CliError::Failed)?;
        } else {
            for path in &report.non_idempotent {
                println!("NON-IDEMPOTENT {path}");
            }
            for entry in &report.corrupt_output {
                println!("CORRUPT-OUTPUT {}  ({})", entry.path, entry.error);
            }
            for entry in &report.comment_loss {
                println!("COMMENT-LOSS {}  ({})", entry.path, entry.detail);
            }
            println!(
                "canonicalize_audit: {} files — {} clean, {} input-rejected, {} read-error, {} non-idempotent, {} corrupt-output, {} comment-loss",
                report.files,
                report.clean,
                report.input_rejected,
                report.read_error,
                report.non_idempotent.len(),
                report.corrupt_output.len(),
                report.comment_loss.len()
            );
        }

        // The floor UNDER the non-empty resolution: every file resolving and every
        // file being input-rejected reads identically here — "0 clean", no failures,
        // exit 0 — so a parser that started rejecting the whole corpus would pass.
        // This audit is the `npm run check` leg invoked with explicit paths, so
        // there is no `default_paths` pin above it to catch that.
        check_graded_nonzero(
            report.files - report.input_rejected - report.read_error,
            "TS/JS sources canonicalized",
        )?;

        if failures > 0 {
            Err(CliError::Failed)
        } else {
            Ok(())
        }
    }
}

/// The language a file is read in, for its reprint and for its comments alike.
#[derive(Debug, Clone, Copy)]
enum Language {
    Js,
    Ts,
}

impl Language {
    /// The path's own, and TypeScript for an extension that names neither.
    fn of(path: &Path) -> Self {
        match Dialect::from_extension(path) {
            Some(Dialect::Js) => Self::Js,
            _ => Self::Ts,
        }
    }

    /// The canonical reprint of `source`: `canonicalize_js`, or for TypeScript, which that one
    /// doesn't read, the same steps around a TypeScript parse, the closing reparse included.
    fn canonicalize(self, source: &str) -> Result<String, CanonicalizeError> {
        match self {
            Self::Js => canonicalize_js(source),
            Self::Ts => {
                let folded = tsv_lang::printing::normalize_carriage_returns(source);
                let parsed = tsv_ts::__private::parse_folded(
                    &folded,
                    tsv_ts::__private::Reading::ts(Some(tsv_ts::Goal::Module)),
                )?;
                let output = tsv_ts::__private::format_canonical(&parsed, folded.text());
                match tsv_ts::__private::parse(&output) {
                    Ok(_) => Ok(output),
                    Err(err) => Err(CanonicalizeError::CorruptOutput(err)),
                }
            }
        }
    }
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

/// Compare an input's comments against its canonical reprint's.
///
/// The canonical reprint may *move* a comment (an own-line comment can become a
/// trailing comment of the preceding node) but must never drop, merge, duplicate,
/// or reorder one. Comment text is whitespace-normalized before comparison because
/// re-indenting the interior of a multi-line block comment is legitimate
/// reformatting; every real failure still surfaces:
///
/// - **dropped** — the list shortens.
/// - **swallowed / merged** — the text itself changes: the tokens that got glued
///   onto the `//` comment's output line land *inside* the comment on reparse.
/// - **duplicated** — the list lengthens.
/// - **reordered** — the list permutes.
///
/// Returns `None` when the comments survive intact, `Some(detail)` naming the first
/// divergence otherwise. A parse failure yields `None`: the input was already
/// accepted by the canonicalizer, and a bad output is the CORRUPT-OUTPUT bucket's.
fn comment_loss(language: Language, input: &str, output: &str) -> Option<String> {
    let before = comment_texts(language, input)?;
    let after = comment_texts(language, output)?;
    if before == after {
        return None;
    }
    // A common prefix that matches means the divergence is a count change.
    match before.iter().zip(&after).position(|(b, a)| b != a) {
        Some(i) => Some(format!(
            "comment {}/{} changed: {} -> {}",
            i + 1,
            before.len(),
            truncate(&before[i]),
            truncate(&after[i])
        )),
        None => Some(format!("comment count {} -> {}", before.len(), after.len())),
    }
}

/// Every comment in `source`, in source order, whitespace-normalized.
///
/// `None` if the source doesn't parse as a strict module.
fn comment_texts(language: Language, source: &str) -> Option<Vec<String>> {
    let program = match language {
        Language::Js => tsv_ts::__private::parse_as(source, tsv_ts::__private::Reading::js(None)),
        Language::Ts => tsv_ts::__private::parse(source),
    }
    .ok()?;
    Some(
        program
            .view()
            .comments(program.comments)
            .iter()
            .map(|c| {
                let text = &source[c.span.start as usize..c.span.end as usize];
                text.split_whitespace().collect::<Vec<_>>().join(" ")
            })
            .collect(),
    )
}

/// Clip a comment's text for a one-line report entry.
fn truncate(text: &str) -> String {
    const MAX: usize = 48;
    if text.chars().count() <= MAX {
        return format!("{text:?}");
    }
    let clipped: String = text.chars().take(MAX).collect();
    format!("{clipped:?}...")
}

#[cfg(test)]
mod tests {
    use super::{Language, comment_texts};
    use std::path::Path;

    #[test]
    fn a_path_names_its_language() {
        for path in ["a.js", "a.mjs", "a.cjs", "a.svelte.js", "a.JS"] {
            assert!(
                matches!(Language::of(Path::new(path)), Language::Js),
                "{path}"
            );
        }
        for path in ["a.ts", "a.mts", "a.cts", "a.svelte.ts", "a.TS"] {
            assert!(
                matches!(Language::of(Path::new(path)), Language::Ts),
                "{path}"
            );
        }
    }

    /// The text is JS alone, and a comment list that is `None` reports no loss.
    #[test]
    fn comments_are_read_in_the_files_language() {
        let source = "f(a < b, c >\n d); // x\n";
        assert_eq!(
            comment_texts(Language::Js, source),
            Some(vec!["// x".to_owned()])
        );
        assert_eq!(comment_texts(Language::Ts, source), None);
    }
}
