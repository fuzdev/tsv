//! Profile the parse→wire emission path.
//!
//! `tsv parse` and the C FFI's `tsv_parse_<lang>` run `parse` + `convert_ast_json_bytes` — the
//! span-only JSON wire; this command times those two phases per file across a corpus, each
//! parse over fresh stores, or with `--warm` over stores kept warm across files and
//! iterations, as every binding keeps them. `--locations` times the Rust `loc` emitter instead
//! (`convert_ast_json_bytes_with_locations`, what `tsv parse --locations` writes), and `--tape`
//! the wire writer's tape copy (`__private::write_tape` and the sink's `finish_words`, over one
//! sink kept across files) — what every binding's `parse_tape_<lang>` runs, and so the parse
//! product the npm packages ship; the binding's hand-over to its host and the JS decode are
//! not timed. Each writer walks the internal AST once and emits its wire directly, so there
//! are no sub-steps to decompose: just `parse` and `write`. `--json` names the writer it timed
//! in its `wire` field (`span` / `loc` / `tape`).
//!
//! Run with `--release`; debug-build numbers aren't meaningful.

use argh::FromArgs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tsv_cli::cli::input::{ParserType, SourceReading};
use tsv_lang::Wire;
use tsv_lang::tape::TapeSink;

use super::profile::{
    WarmStores, format_duration, format_size, lang_token, median_us, resolve_profile_files,
};
use crate::cli::CliError;

/// Bench-corpus exclusions, mirrored from `benches/js/lib/corpus.ts`:
/// declaration files and build output add noise without exercising new
/// code paths.
fn is_bench_corpus_excluded(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.ends_with(".d.ts") || s.contains("/build/") || s.contains("/dist/")
}

/// Profile the parse→wire emission path (`parse` + the span-only JSON writer, or `--tape`'s
/// tape copy).
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "json_profile")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent CLI switches; `--locations` and `--tape` are refused together at run"
)]
pub struct JsonProfileCommand {
    /// number of iterations (default: 5)
    #[argh(option, default = "5")]
    iterations: usize,

    /// emit JSON
    #[argh(switch)]
    json: bool,

    /// time the `loc` emitter (`convert_ast_json_bytes_with_locations`, what
    /// `tsv parse --locations` writes) instead of the span-only JSON wire
    #[argh(switch)]
    locations: bool,

    /// time the wire writer's tape copy (`write_tape` + `finish_words`, what every binding's
    /// tape parse runs) instead of the JSON wire
    #[argh(switch)]
    tape: bool,

    /// parse into stores kept warm across files and iterations, as every binding does;
    /// by default each parse takes fresh stores
    #[argh(switch)]
    warm: bool,

    /// run each iteration as a SWEEP — every file once a round, rounds outer — instead of
    /// repeating each file back to back; a repeat loop reads parse well below what a pass over
    /// many files costs (predictor and cache state carry over), so take any absolute time set
    /// beside another tool's sweep from this mode
    #[argh(switch)]
    sweep: bool,

    /// file paths, directories, or glob patterns
    #[argh(positional)]
    paths: Vec<String>,
}

impl JsonProfileCommand {
    pub(crate) fn run(self) -> Result<(), CliError> {
        let (files, skipped) =
            resolve_profile_files(&self.paths, |p| !is_bench_corpus_excluded(p))?;
        let wire = match (self.locations, self.tape) {
            (true, true) => {
                eprintln!("--locations and --tape name two writers; pick one");
                return Err(CliError::Failed);
            }
            (true, false) => Writer::Json(Wire::Loc),
            (false, true) => Writer::Tape,
            (false, false) => Writer::Json(Wire::Span),
        };
        let mut sink = TapeSink::new();

        let mut results = Vec::new();
        let mut parse_errors = 0usize;
        let mut warm = self.warm.then(WarmStores::default);

        let mut loaded: Vec<LoadedFile> = Vec::with_capacity(files.len());
        for path in &files {
            match std::fs::read_to_string(path) {
                Ok(source) => loaded.push(LoadedFile::new(path, source)),
                Err(_) => parse_errors += 1,
            }
        }
        let mut once = |f: &mut LoadedFile| {
            if f.failed {
                return;
            }
            if profile_once(
                &f.source,
                f.reading,
                wire,
                warm.as_mut(),
                &mut sink,
                &mut f.steps,
                &mut f.meta,
            )
            .is_err()
            {
                f.failed = true;
            }
        };
        if self.sweep {
            for _ in 0..self.iterations {
                loaded.iter_mut().for_each(&mut once);
            }
        } else {
            for f in &mut loaded {
                for _ in 0..self.iterations {
                    once(f);
                }
            }
        }
        for f in loaded {
            match f.into_result() {
                Some(result) => results.push(result),
                None => parse_errors += 1,
            }
        }

        if results.is_empty() {
            eprintln!("No files profiled successfully ({parse_errors} parse errors).");
            return Ok(());
        }

        let aggregates = aggregate(&results);

        if self.json {
            print_json(
                &aggregates,
                &results,
                self.iterations,
                self.sweep,
                parse_errors,
                skipped,
                wire,
            );
        } else {
            print_report(
                &aggregates,
                self.iterations,
                self.sweep,
                parse_errors,
                skipped,
                wire,
            );
        }

        // Session perf counters, when built with `--features _internal_census` (no-op otherwise).
        tsv_lang::census::report();

        Ok(())
    }
}

/// The writer a run times.
#[derive(Clone, Copy)]
enum Writer {
    /// A JSON wire: span-only or `loc`-bearing.
    Json(Wire),
    /// The span-only wire's tape, written by the wire writer's tape copy.
    Tape,
}

/// What one write produced. A JSON wire's bytes are handed back rather than dropped inside
/// the write's timed region, so their free is charged to neither phase; the tape stays in
/// the sink, which keeps it until the next document.
enum Written {
    Json(Vec<u8>),
    Tape(usize),
}

impl Written {
    fn len(&self) -> usize {
        match self {
            Self::Json(bytes) => bytes.len(),
            Self::Tape(len) => *len,
        }
    }
}

/// Per-file medians for each phase (µs).
struct FileResult {
    path: PathBuf,
    size: usize,
    wire_bytes: usize,
    parser_type: ParserType,
    multibyte: bool,
    parse_us: f64,
    write_us: f64,
}

/// Raw per-iteration durations for each phase.
#[derive(Default)]
struct StepDurations {
    parse: Vec<Duration>,
    write: Vec<Duration>,
}

/// Per-file facts recorded on the first iteration only.
struct IterMeta {
    multibyte: bool,
    wire_bytes: usize,
}

/// One file's source and what its iterations have timed so far.
struct LoadedFile {
    path: PathBuf,
    source: String,
    reading: SourceReading,
    steps: StepDurations,
    meta: Option<IterMeta>,
    /// An iteration failed (a parse error or a refused tape); the file takes no more.
    failed: bool,
}

impl LoadedFile {
    fn new(path: &Path, source: String) -> Self {
        Self {
            path: path.to_path_buf(),
            reading: SourceReading::from_path(path),
            source,
            steps: StepDurations::default(),
            meta: None,
            failed: false,
        }
    }

    /// The file's per-phase medians, or `None` when an iteration failed or none ran.
    fn into_result(self) -> Option<FileResult> {
        if self.failed {
            return None;
        }
        let meta = self.meta?;
        let median = |mut v: Vec<Duration>| {
            v.sort();
            median_us(&v)
        };
        Some(FileResult {
            path: self.path,
            size: self.source.len(),
            wire_bytes: meta.wire_bytes,
            parser_type: self.reading.parser,
            multibyte: meta.multibyte,
            parse_us: median(self.steps.parse),
            write_us: median(self.steps.write),
        })
    }
}

/// One iteration of the parse path: `parse`, then the writer `wire` names — the span-only
/// JSON writer (`convert_ast_json_bytes`), the `loc` emitter
/// (`convert_ast_json_bytes_with_locations`), or the tape copy (`write_tape` into `sink`, then
/// `finish_words`). With `warm` the parse goes into its language's warm stores (`parse_into`),
/// whose take and park sit outside both timed regions; without it, into fresh stores.
fn profile_once(
    source: &str,
    reading: SourceReading,
    wire: Writer,
    warm: Option<&mut WarmStores>,
    sink: &mut TapeSink,
    steps: &mut StepDurations,
    meta: &mut Option<IterMeta>,
) -> Result<(), String> {
    // One writer call for any language: `$lang` names the crate, `$parsed` what its writers take.
    macro_rules! write {
        ($lang:ident, $parsed:expr) => {
            match wire {
                Writer::Json(Wire::Span) => Ok(Written::Json(
                    $lang::__private::convert_ast_json_bytes($parsed, source),
                )),
                Writer::Json(Wire::Loc) => Ok(Written::Json(
                    $lang::__private::convert_ast_json_bytes_with_locations($parsed, source),
                )),
                Writer::Tape => {
                    $lang::__private::write_tape($parsed, source, sink);
                    sink.finish_words()
                        .map(|(_, len)| Written::Tape(len))
                        .map_err(|e| format!("tape refused: {e}"))
                }
            }
        };
    }
    let written = match (reading.parser, warm) {
        (ParserType::TypeScript, None) => time_phases(
            steps,
            &mut (),
            |()| tsv_ts::__private::parse_as(source, reading.reading),
            |ast, ()| write!(tsv_ts, ast),
        )?,
        (ParserType::TypeScript, Some(warm)) => warm.ts.with(|stores| {
            time_phases(
                steps,
                stores,
                |stores| tsv_ts::__private::parse_as_into(source, reading.reading, stores),
                |program, stores| write!(tsv_ts, tsv_ts::__private::parsed_ref(program, stores)),
            )
        })?,
        (ParserType::Svelte, None) => time_phases(
            steps,
            &mut (),
            |()| tsv_svelte::__private::parse(source),
            |ast, ()| write!(tsv_svelte, ast),
        )?,
        (ParserType::Svelte, Some(warm)) => warm.svelte.with(|stores| {
            time_phases(
                steps,
                stores,
                |stores| tsv_svelte::__private::parse_into(source, stores),
                |root, stores| write!(tsv_svelte, tsv_svelte::__private::parsed_ref(root, stores)),
            )
        })?,
        (ParserType::Css, None) => time_phases(
            steps,
            &mut (),
            |()| tsv_css::__private::parse(source),
            |ast, ()| write!(tsv_css, ast),
        )?,
        (ParserType::Css, Some(warm)) => warm.css.with(|stores| {
            time_phases(
                steps,
                stores,
                |stores| tsv_css::__private::parse_into(source, stores),
                |stylesheet, stores| {
                    write!(tsv_css, tsv_css::__private::parsed_ref(stylesheet, stores))
                },
            )
        })?,
    };

    if meta.is_none() {
        *meta = Some(IterMeta {
            // `ByteToCharMap::has_multibyte` is exactly this — a table is built only for a
            // non-ASCII source — so ask the byte scan rather than building one to read a flag.
            multibyte: !source.is_ascii(),
            wire_bytes: written.len(),
        });
    }
    Ok(())
}

/// The timed phases every language shares, warm or not: `parse`, then `write`, each pushed to
/// its column. `state` is what both closures read — a language's warm stores, or nothing —
/// handed to each in turn so neither holds it across the other.
fn time_phases<S, P>(
    steps: &mut StepDurations,
    state: &mut S,
    parse: impl FnOnce(&mut S) -> tsv_lang::Result<P>,
    write: impl FnOnce(&P, &S) -> Result<Written, String>,
) -> Result<Written, String> {
    let t = Instant::now();
    let ast = parse(state).map_err(|e| format!("parse error: {e:#}"))?;
    steps.parse.push(t.elapsed());
    let t = Instant::now();
    let written = write(&ast, state)?;
    steps.write.push(t.elapsed());
    Ok(written)
}

/// Sums of per-file medians for one language.
#[derive(Default)]
struct LangAggregate {
    files: usize,
    size: usize,
    wire_bytes: usize,
    multibyte_files: usize,
    parse_us: f64,
    write_us: f64,
}

fn aggregate(results: &[FileResult]) -> Vec<(ParserType, LangAggregate)> {
    let mut out: Vec<(ParserType, LangAggregate)> = Vec::new();
    for r in results {
        let agg = match out.iter_mut().find(|(t, _)| *t == r.parser_type) {
            Some((_, agg)) => agg,
            None => {
                out.push((r.parser_type, LangAggregate::default()));
                // SAFETY: just pushed
                #[expect(clippy::unwrap_used)]
                let last = out.last_mut().unwrap();
                &mut last.1
            }
        };
        agg.files += 1;
        agg.size += r.size;
        agg.wire_bytes += r.wire_bytes;
        agg.multibyte_files += usize::from(r.multibyte);
        agg.parse_us += r.parse_us;
        agg.write_us += r.write_us;
    }
    out
}

fn print_report(
    aggregates: &[(ParserType, LangAggregate)],
    iterations: usize,
    sweep: bool,
    parse_errors: usize,
    skipped: usize,
    wire: Writer,
) {
    let (writer, product) = match wire {
        Writer::Json(Wire::Span) => ("convert_ast_json_bytes, the span-only writer", "wire JSON"),
        Writer::Json(Wire::Loc) => (
            "convert_ast_json_bytes_with_locations, the loc writer",
            "wire JSON",
        ),
        Writer::Tape => ("write_tape + finish_words, the tape writer", "tape"),
    };
    for (parser_type, a) in aggregates {
        eprintln!(
            "{} — {} files, {} source, {} {product}, {} multibyte",
            lang_token(*parser_type),
            a.files,
            format_size(a.size),
            format_size(a.wire_bytes),
            a.multibyte_files,
        );
        eprintln!("  parse  {:>10}", format_duration(a.parse_us));
        eprintln!(
            "  write  {:>10}  ({writer} — one pass over the internal AST)",
            format_duration(a.write_us)
        );
        eprintln!();
    }

    let order = if sweep {
        "sweeps"
    } else {
        "each file repeated"
    };
    let mut notes = vec![format!(
        "iterations: {iterations}, {order} (sums of per-file medians)"
    )];
    if parse_errors > 0 {
        notes.push(format!("{parse_errors} files skipped (parse errors)"));
    }
    if skipped > 0 {
        notes.push(format!("{skipped} input_invalid skipped"));
    }
    eprintln!("{}", notes.join(", "));
}

fn print_json(
    aggregates: &[(ParserType, LangAggregate)],
    results: &[FileResult],
    iterations: usize,
    sweep: bool,
    parse_errors: usize,
    skipped: usize,
    wire: Writer,
) {
    let languages: serde_json::Map<String, serde_json::Value> = aggregates
        .iter()
        .map(|(parser_type, a)| {
            let lang = serde_json::json!({
                "files": a.files,
                "size_bytes": a.size,
                "wire_bytes": a.wire_bytes,
                "multibyte_files": a.multibyte_files,
                "parse_us": a.parse_us,
                "write_us": a.write_us,
            });
            (lang_token(*parser_type).to_string(), lang)
        })
        .collect();

    let files: Vec<serde_json::Value> = results
        .iter()
        .map(|r| {
            serde_json::json!({
                "path": r.path.to_string_lossy(),
                "lang": lang_token(r.parser_type),
                "size_bytes": r.size,
                "wire_bytes": r.wire_bytes,
                "multibyte": r.multibyte,
                "parse_us": r.parse_us,
                "write_us": r.write_us,
            })
        })
        .collect();

    let output = serde_json::json!({
        // the writer timed: the span-only JSON wire, the `loc` one, or the tape
        "wire": match wire {
            Writer::Json(Wire::Span) => "span",
            Writer::Json(Wire::Loc) => "loc",
            Writer::Tape => "tape",
        },
        "iterations": iterations,
        "sweep": sweep,
        "parse_errors": parse_errors,
        "skipped": skipped,
        "languages": languages,
        "files": files,
    });

    super::print_json_pretty(&output);
}
