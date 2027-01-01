pub mod arena_stats;
pub mod ast_census;
pub mod ast_demand_census;
pub mod ast_diff;
pub mod authoring_audit;
pub mod binding_audit;
// Requires the `_internal_comment_check` feature — it drives the print-once ledger (invariant 5).
#[cfg(feature = "_internal_comment_check")]
pub mod blank_audit;
pub mod buffer_sizes;
pub mod build_fanout_audit;
pub mod build_visit_census;
pub mod canonical_compile;
pub mod canonical_parse;
pub mod canonicalize_audit;
pub mod census_audit;
pub mod check;
#[cfg(feature = "_internal_comment_check")]
pub mod comment_audit;
pub mod compare;
pub mod compile_compare;
pub mod compile_conformance_audit;
pub mod compile_corpus_compare;
pub mod compile_fixture_init;
pub mod compile_fixtures_validate;
pub mod compile_fuzz;
pub mod compile_parity;
pub mod compile_profile;
pub mod conformance_audit;
pub mod erase_comment_census;
pub mod fabrication_audit;
pub mod fixture_init;
pub mod fixtures_audit;
pub mod fixtures_update;
pub mod fixtures_update_formatted;
pub mod fixtures_update_parsed;
pub mod fixtures_validate;
pub mod format_prettier;
pub mod fuzz;
#[cfg(feature = "_internal_comment_check")]
pub mod gap_audit;
// Requires the `_internal_comment_check` feature — `pristine_format`'s dirty check drives the
// ledger.
#[cfg(feature = "_internal_comment_check")]
pub mod ignore_audit;
pub mod imports;
pub mod imports_fixtures_update;
pub mod imports_fixtures_validate;
pub mod json_profile;
pub mod lex_diff;
pub mod line_width;
pub mod loc_wires;
pub mod metrics;
pub mod neutrality_audit;
pub mod paren_audit;
pub mod profile;
pub mod razor_audit;
pub mod render_audit;
pub mod render_compare;
pub mod roundtrip_audit;
pub mod scan_audit;
pub mod schema_audit;
pub mod strip;
pub mod strip_fixtures_validate;
#[cfg(feature = "_internal_swallow_check")]
pub mod swallow_audit;
pub mod tape;
pub mod test262;
pub mod ts_fixture_audit;
pub mod tsc_conformance;
pub mod type_sizes;
pub mod variant_audit;
#[cfg(feature = "_internal_verbatim_check")]
pub mod verbatim_audit;
pub mod width_audit;

use crate::cli::CliError;
use crate::fixtures::Fixture;
use futures_util::stream::{self, Stream, StreamExt};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use tokio::task::JoinError;
use tsv_cli::cli::input::{Input, InputArgs, SourceReading};
use tsv_ts::__private::Reading;
use tsv_ts::Dialect;

/// Create a tokio runtime for async operations.
///
/// Debug tools need async for sidecar communication. Runtime creation
/// failure is unrecoverable, so panicking is appropriate.
///
/// `thread_stack_size` is what makes this a `Builder` rather than `Runtime::new()`
/// (identical otherwise): these threads do not merely *await* the sidecar, they run
/// tsv's own parser and printer. That is [`spawn_work_stream`]'s stated purpose — its
/// `tokio::spawn` exists so "the CPU-bound Rust work (parse, format, serde, diff) runs
/// across all runtime workers" — and `roundtrip_audit` formats inside its
/// `buffer_unordered` body while sweeping the pinned prettier suites. Left at tokio's
/// 2 MiB default, that is a route whose depth ceiling is ~16x lower than every other one
/// tsv dispatches language work on, and a stack overflow is catchable under no profile:
/// one pathological file in an arbitrary corpus aborts the sweep instead of reporting
/// itself. The size is a reservation (lazy commit, ~0 RSS) and spawn cost is flat from
/// 2 MiB to 32 MiB — see `tsv_lang::STACK_SIZE`, whose constant this is.
#[expect(clippy::expect_used)]
pub fn create_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(tsv_lang::STACK_SIZE)
        .build()
        .expect("Failed to create tokio runtime")
}

/// Resolve a content-processing command's input — the `--content` / `--stdin` / `<file>`
/// trio they all share — printing the resolution error. The shared front door for every
/// such command, so the input contract documented in the root `CLAUDE.md` has one
/// implementation rather than one per command.
///
/// `--parser` says what the input is read as, a path's extension where it isn't given, as
/// `tsv parse` reads its own. A `--content` / `--stdin` input has no path, so it names no goal.
///
/// `fail` is the command's own failure variant: [`CliError::Failed`] for most, and
/// [`CliError::Errored`] for `compile_compare`, whose `0` parity / `1` diff / `2` error
/// dialect reserves exit 1 for a reported difference.
///
/// # Errors
///
/// Returns `fail` when the input arguments don't resolve (no input, a conflicting pair, an
/// unreadable file, a missing `--parser`).
pub fn resolve_input_or_fail(
    args: InputArgs,
    fail: CliError,
) -> Result<(Input, SourceReading), CliError> {
    args.resolve().map_err(|e| {
        eprintln!("Error: {e}");
        fail
    })
}

/// How a corpus server's request asks for its source to be read: its `goal` and `dialect`, each
/// TypeScript's alone, as every binding has it. No goal is the module goal.
///
/// # Errors
///
/// The malformed request's message: an unknown value, or either one on another language.
fn request_reading(
    server: &str,
    is_typescript: bool,
    language: &str,
    goal: Option<&str>,
    dialect: Option<&str>,
) -> Result<Reading, String> {
    if !is_typescript {
        for (key, value) in [("goal", goal), ("dialect", dialect)] {
            if let Some(value) = value {
                return Err(format!(
                    "{key} {value:?} on {language:?}, which has none, in a {server} request"
                ));
            }
        }
    }
    let goal = match goal {
        None => tsv_ts::Goal::Module,
        Some(goal) => goal
            .parse::<tsv_ts::Goal>()
            .map_err(|_| format!("unknown goal {goal:?} in a {server} request"))?,
    };
    let dialect = match dialect {
        None => Dialect::Ts,
        Some(dialect) => dialect
            .parse::<Dialect>()
            .map_err(|_| format!("unknown dialect {dialect:?} in a {server} request"))?,
    };
    Ok(Reading {
        goal: Some(goal),
        dialect,
    })
}

/// Print `text`, ensuring it ends with exactly one trailing newline.
pub(crate) fn print_block(text: &str) {
    print!("{text}");
    if !text.ends_with('\n') {
        println!();
    }
}

/// The index just past a run of ASCII whitespace starting at byte `i`.
pub(crate) fn skip_ascii_whitespace(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// Read a repo document a command audits, printing the error on a miss.
///
/// # Errors
///
/// Returns [`CliError::Failed`] when the file cannot be read.
pub(crate) fn read_doc(path: &Path) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|e| {
        eprintln!("Error reading {}: {e}", path.display());
        CliError::Failed
    })
}

/// Print `value` as tab-indented JSON on stdout. `on_error` is the command's exit class for a
/// serialization failure.
///
/// # Errors
///
/// Returns `on_error` when `value` fails to serialize.
pub(crate) fn print_json_tabs<T: serde::Serialize>(
    value: &T,
    on_error: CliError,
) -> Result<(), CliError> {
    match crate::json::to_json_with_tabs(value) {
        Ok(json) => {
            println!("{json}");
            Ok(())
        }
        Err(e) => {
            eprintln!("Error serializing JSON: {e}");
            Err(on_error)
        }
    }
}

/// Answer NDJSON requests read from stdin until it closes — the `--stdin` server the corpus
/// tools drive a long-lived process through (`imports`, `strip`, `tape`, `loc_wires`,
/// `compile_parity`; each command's module doc states its request and reply). One request
/// per line, a blank line skipped, each answered by exactly one line on stdout, flushed
/// before the next request is read, so a client awaits one reply per request.
///
/// `answer` takes the request (running tsv's work under [`catch_request_panic`]) and returns
/// the reply line, its newline left to the server. A request that does not deserialize, or
/// one `answer` refuses (`Err`, a request no tsv verdict answers), is a harness bug, not a
/// verdict: it ends the process with an error, the malformed one named by `command`.
///
/// # Errors
///
/// Returns [`CliError::Failed`] on a malformed or refused request, or when stdin / stdout
/// fails.
pub(crate) fn serve_ndjson<R: serde::de::DeserializeOwned>(
    command: &str,
    mut answer: impl FnMut(&R) -> Result<Vec<u8>, String>,
) -> Result<(), CliError> {
    use std::io::{BufRead, Write};
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut line = String::new();
    loop {
        line.clear();
        let read = input.read_line(&mut line).map_err(|e| {
            eprintln!("Error: reading stdin: {e}");
            CliError::Failed
        })?;
        if read == 0 {
            return Ok(());
        }
        if line.trim().is_empty() {
            continue;
        }
        let request: R = serde_json::from_str(&line).map_err(|e| {
            eprintln!("Error: malformed {command} request: {e}");
            CliError::Failed
        })?;
        let reply = answer(&request).map_err(|e| {
            eprintln!("Error: {e}");
            CliError::Failed
        })?;
        let written = out
            .write_all(&reply)
            .and_then(|()| out.write_all(b"\n"))
            .and_then(|()| out.flush());
        if let Err(e) = written {
            eprintln!("Error: writing stdout: {e}");
            return Err(CliError::Failed);
        }
    }
}

/// Run `f` under `catch_unwind` — one [`serve_ndjson`] request's tsv work, so a panic
/// answers as a panic rather than ending the server (the `corpus` profile unwinds). `Err`
/// is the panic's message.
pub(crate) fn catch_request_panic<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .map_err(|payload| crate::audit::panic_hook::panic_message(payload.as_ref()).to_owned())
}

/// Print `value` as `serde_json`'s two-space pretty JSON on stdout. Takes a built `Value`
/// rather than any `Serialize`, because a `Value`'s alternate `Display` is that same pretty
/// form and cannot fail — so there is no serialization error to swallow.
pub(crate) fn print_json_pretty(value: &serde_json::Value) {
    println!("{value:#}");
}

/// Write `value` as compact JSON to the manifest file at `path`.
///
/// # Errors
///
/// Returns [`CliError::Failed`] when the file cannot be created or written.
pub(crate) fn write_manifest_json<T: serde::Serialize>(
    path: &Path,
    value: &T,
) -> Result<(), CliError> {
    let file = std::fs::File::create(path).map_err(|e| {
        eprintln!("Error creating manifest {}: {e}", path.display());
        CliError::Failed
    })?;
    serde_json::to_writer(std::io::BufWriter::new(file), value).map_err(|e| {
        eprintln!("Error writing manifest: {e}");
        CliError::Failed
    })
}

/// Truncate `s` to `max` chars (char-boundary safe), appending `…` when cut.
pub(crate) fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}…")
    }
}

/// [`truncate_chars`] that also names the full length when it cuts: `… (N chars)`.
pub(crate) fn truncate_chars_counted(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}… ({count} chars)")
    }
}

/// A sidecar error's message with its remediation hint on a second line, when it has one —
/// for a command that reports the error as text rather than printing the hint itself.
pub(crate) fn describe_sidecar_error(error: &crate::sidecar::SidecarError) -> String {
    match error.hint() {
        "" => error.to_string(),
        hint => format!("{error}\nhint: {hint}"),
    }
}

/// Walk `tests/fixtures`, returning [`CliError::Failed`] (after printing a
/// message) on a missing directory or a walk error. The shared front door for
/// every `fixtures_*` command.
///
/// # Errors
///
/// Returns [`CliError::Failed`] when the fixtures directory is missing or the
/// walk fails.
pub fn walk_fixtures_or_fail() -> Result<Vec<Fixture>, CliError> {
    let fixtures_dir = Path::new("tests/fixtures");
    if !fixtures_dir.exists() {
        eprintln!("Error: fixtures directory not found: tests/fixtures");
        return Err(CliError::Failed);
    }
    crate::fixtures::walk_fixtures(fixtures_dir).map_err(|e| {
        eprintln!("Error walking fixtures: {e}");
        CliError::Failed
    })
}

/// Walk and filter by the given patterns, returning [`CliError::Failed`] (after
/// the standard "no matches" message) when nothing matches. On success returns
/// `(matches, total_before_filter)` — the total feeds the "matched N of M"
/// summaries. Commands that scope further (e.g. `fixtures_audit`'s
/// divergence-only default) call [`walk_fixtures_or_fail`] and handle the filter
/// / empty case themselves.
///
/// # Errors
///
/// Returns [`CliError::Failed`] when the walk fails or no fixture matches the
/// filters.
pub fn walk_and_filter(filters: &[String]) -> Result<(Vec<Fixture>, usize), CliError> {
    filter_fixtures(walk_fixtures_or_fail()?, filters)
}

/// Filter `all` by the given patterns (OR), returning `(matches, total)` or
/// [`CliError::Failed`] (after the standard "no matches" message) when the filter
/// selects nothing. Split from [`walk_and_filter`] so the empty-match policy is
/// unit-testable without walking the tree.
fn filter_fixtures(
    all: Vec<Fixture>,
    filters: &[String],
) -> Result<(Vec<Fixture>, usize), CliError> {
    let total = all.len();
    let matches: Vec<_> = all
        .into_iter()
        .filter(|f| f.matches_filters(filters))
        .collect();
    if matches.is_empty() {
        if filters.is_empty() {
            eprintln!("No fixtures found");
        } else {
            eprintln!("No fixtures found matching: {}", filters.join(" "));
        }
        return Err(CliError::Failed);
    }
    Ok((matches, total))
}

/// Print the `--list` view of a fixture set: each fixture's path and input file,
/// then a `Total` (no filters) or `Matched N of M` (with filters) line. Shared by
/// the `fixtures_*` commands' list mode; `total` is the count before filtering.
pub fn print_fixture_list(fixtures: &[Fixture], filters: &[String], total: usize) {
    println!("Found fixtures:");
    for fixture in fixtures {
        println!("  {} ({})", fixture.relative_path, fixture.input_file);
    }
    if filters.is_empty() {
        println!("\nTotal: {}", fixtures.len());
    } else {
        println!("\nMatched: {} of {} fixtures", fixtures.len(), total);
    }
}

/// Recursively collect every `*.rs` file under `dir` into `out`. Shared by the
/// `metrics` and `scan_audit` commands (an unreadable directory is skipped).
pub fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The order [`spawn_work_stream`] yields results in.
pub enum ResultOrder {
    /// Input order — deterministic progress lines (`buffered`).
    Input,
    /// Completion order — results arrive as tasks finish (`buffer_unordered`).
    Completion,
}

/// A stream of joined work-task results, as produced by [`spawn_work_stream`].
type WorkTaskStream<T> = Pin<Box<dyn Stream<Item = Result<T, JoinError>>>>;

/// Spawn `work(item)` for every item on the bulk sidecar pool, returning a
/// stream of join results — join each with [`task_result`].
///
/// Generic over the work item (a [`Fixture`], a [`CompileFixture`], a corpus
/// `PathBuf`, …) so every bulk sidecar command shares one fan-out shape.
///
/// Each task is `tokio::spawn`ed so the CPU-bound Rust work (parse, format,
/// serde, diff) runs across all runtime workers: `buffered`/`buffer_unordered`
/// alone only interleaves at await points on the single stream-driving task,
/// which would serialize that work on one core. The JS side (prettier/parsers/
/// the compile oracle) is spread over the small sidecar pool sized by
/// `init_bulk_pool`. `order` picks input order (deterministic progress lines)
/// vs completion order.
///
/// [`CompileFixture`]: crate::compile_fixtures::CompileFixture
///
/// The stream is boxed to unify the two combinator types behind one return; the
/// per-item vtable poll is negligible against each item's parse/format cost.
pub fn spawn_work_stream<I, F, Fut>(
    items: Vec<I>,
    order: ResultOrder,
    work: F,
) -> WorkTaskStream<Fut::Output>
where
    I: Send + 'static,
    F: Fn(I) -> Fut + 'static,
    Fut: Future + Send + 'static,
    Fut::Output: Send + 'static,
{
    let concurrency = crate::sidecar::init_bulk_pool();
    let tasks = stream::iter(items).map(move |item| tokio::spawn(work(item)));
    match order {
        ResultOrder::Input => Box::pin(tasks.buffered(concurrency)),
        ResultOrder::Completion => Box::pin(tasks.buffer_unordered(concurrency)),
    }
}

/// Unwrap a joined `tokio::spawn` result, mapping a task panic to
/// [`CliError::TaskPanic`] (the message reads `{what} task panicked`). The shared
/// join-error arm of every [`spawn_work_stream`] driver.
///
/// # Errors
///
/// Returns [`CliError::TaskPanic`] when the joined task panicked.
pub fn task_result<T>(joined: Result<T, JoinError>, what: &str) -> Result<T, CliError> {
    joined.map_err(|e| {
        eprintln!("{what} task panicked: {e}");
        CliError::TaskPanic
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request's value comes back as it is, and a panic as its message, the next
    /// request answering normally.
    #[test]
    fn catch_request_panic_answers_a_panic_as_its_message() {
        assert_eq!(catch_request_panic(|| 3_u8), Ok(3));
        let caught = {
            let _lock = crate::audit::panic_hook::hook_test_lock();
            let _quiet = crate::audit::panic_hook::SuppressedPanicHook::install();
            catch_request_panic(|| -> u8 { std::panic::panic_any("a probe panic") })
        };
        assert_eq!(caught, Err("a probe panic".to_owned()));
        assert_eq!(catch_request_panic(|| 7_u8), Ok(7));
    }

    #[test]
    fn a_request_names_its_goal_and_dialect_for_typescript_alone() {
        let typescript = |goal, dialect| request_reading("tape", true, "typescript", goal, dialect);
        assert_eq!(
            typescript(None, None),
            Ok(Reading::ts(Some(tsv_ts::Goal::Module)))
        );
        assert_eq!(
            typescript(Some("script"), Some("js")),
            Ok(Reading::js(Some(tsv_ts::Goal::Script)))
        );
        assert_eq!(
            typescript(None, Some("ts")),
            Ok(Reading::ts(Some(tsv_ts::Goal::Module)))
        );
        assert!(typescript(None, Some("jsx")).is_err_and(|e| e.contains("unknown dialect")));
        assert!(typescript(Some("sloppy"), None).is_err_and(|e| e.contains("unknown goal")));
        for (goal, dialect) in [(Some("module"), None), (None, Some("ts"))] {
            assert!(
                request_reading("tape", false, "css", goal, dialect)
                    .is_err_and(|e| e.contains("which has none"))
            );
        }
    }

    fn fixture(relative_path: &str) -> Fixture {
        Fixture {
            path: relative_path.into(),
            relative_path: relative_path.to_string(),
            input_file: "input.svelte".to_string(),
        }
    }

    #[test]
    fn filter_fixtures_no_matches_without_filters_fails() {
        // Empty input → no matches → the "No fixtures found" failure path.
        assert_eq!(
            filter_fixtures(Vec::new(), &[]).err(),
            Some(CliError::Failed)
        );
    }

    #[test]
    fn filter_fixtures_no_matches_with_filters_fails() {
        assert_eq!(
            filter_fixtures(Vec::new(), &["zzz_no_match".to_string()]).err(),
            Some(CliError::Failed)
        );
    }

    #[test]
    fn filter_fixtures_empty_filters_keep_all() {
        // No filters means everything matches; total equals the input count.
        let all = vec![fixture("a/b"), fixture("c/d")];
        let got = filter_fixtures(all, &[]).map(|(matches, total)| (matches.len(), total));
        assert_eq!(got, Ok((2, 2)));
    }

    #[test]
    fn filter_fixtures_keeps_matches_case_insensitively_and_reports_total() {
        let all = vec![
            fixture("svelte/elements/block"),
            fixture("typescript/calls/chain"),
            fixture("css/at_rules/media"),
        ];
        // OR over case-insensitive substrings of relative_path; `total` is the
        // pre-filter count for the "matched N of M" summaries.
        let got = filter_fixtures(all, &["CALLS".to_string(), "css".to_string()]).map(
            |(matches, total)| {
                (
                    matches
                        .into_iter()
                        .map(|f| f.relative_path)
                        .collect::<Vec<_>>(),
                    total,
                )
            },
        );
        assert_eq!(
            got,
            Ok((
                vec![
                    "typescript/calls/chain".to_string(),
                    "css/at_rules/media".to_string()
                ],
                3
            ))
        );
    }

    #[test]
    fn task_result_passes_through_ok() {
        assert_eq!(task_result(Ok::<i32, JoinError>(5), "validation"), Ok(5));
    }

    #[test]
    fn task_result_maps_join_failure_to_task_panic() {
        // Manufacture a JoinError by aborting a never-completing task (no panic
        // trace on stderr). task_result maps any JoinError to TaskPanic — the
        // exit-code-2 contract.
        let rt = create_runtime();
        let joined = rt.block_on(async {
            let handle = tokio::spawn(std::future::pending::<i32>());
            handle.abort();
            handle.await
        });
        assert_eq!(
            task_result(joined, "validation").err(),
            Some(CliError::TaskPanic)
        );
    }
}
