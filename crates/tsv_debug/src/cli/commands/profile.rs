use argh::FromArgs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::cli::CliError;
use tsv_cli::cli::input::ParserType;

/// Profile parse + format timing on files or directories.
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "profile")]
#[expect(clippy::struct_excessive_bools)] // CLI flags; `run` folds `--bind` / `--strip` into a `Mode`
pub struct ProfileCommand {
    /// number of iterations (default: 10)
    #[argh(option, default = "10")]
    iterations: usize,

    /// emit JSON
    #[argh(switch)]
    json: bool,

    /// measure parse vs lower+bind (tsv_check) instead of parse vs format;
    /// TypeScript files only. Prints peak RSS (VmHWM) once at the end.
    #[argh(switch)]
    bind: bool,

    /// measure parse vs the type strip (`tsv_ts::strip`) instead of parse vs format;
    /// TypeScript files only. The `format` column is the strip's time less the parse's
    /// (its walk + blank), so `total` is the whole strip
    #[argh(switch)]
    strip: bool,

    /// with --bind: print the deterministic flow-construction anchors
    /// (flow-node density = flow nodes / AST nodes, dead-label fraction)
    /// summed over the corpus
    #[argh(switch)]
    flow_stats: bool,

    /// parse into stores kept warm across files and iterations, as `tsv format`'s
    /// `Formatter`, the public free functions and every binding do; by default each parse
    /// takes fresh stores. Format mode only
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

impl ProfileCommand {
    pub(crate) fn run(self) -> Result<(), CliError> {
        if self.bind && self.strip {
            eprintln!("Error: --bind and --strip each replace the format column; pass one");
            return Err(CliError::Failed);
        }
        if self.warm && (self.bind || self.strip) {
            eprintln!("Error: --warm times the format path; it takes no --bind or --strip");
            return Err(CliError::Failed);
        }
        let mode = if self.bind {
            Mode::Bind
        } else if self.strip {
            Mode::Strip
        } else {
            Mode::Format
        };
        // Bind is TypeScript-only (the checker binds no Svelte/CSS): drop the other
        // languages up front so the "format" column is a bind time. The strip takes what a
        // module loader strips: `.ts` / `.mts` / `.cts`, no declaration file.
        let (files, skipped) = resolve_profile_files(&self.paths, |p| {
            let name = p.to_string_lossy();
            match mode {
                Mode::Format => true,
                Mode::Bind => ParserType::from_extension(&name) == ParserType::TypeScript,
                Mode::Strip => is_strippable(&name),
            }
        })?;

        let mut results = Vec::new();

        // One `DocArena` reused across every file and iteration with `reset()`
        // between them — the doc arena's lifecycle in `tsv_cli format`'s worker
        // loop and the bindings' per-thread slot (`tsv_lang::doc::arena::with_doc_arena`),
        // so the format phase is product-shaped (arena growth amortizes across the corpus
        // instead of recurring per call). Every parse takes fresh stores unless `--warm`
        // keeps them across files and iterations too.
        let mut doc_arena = tsv_lang::doc::arena::DocArena::new();
        let mut warm = self.warm.then(WarmStores::default);

        let mut loaded: Vec<LoadedFile> = Vec::with_capacity(files.len());
        for path in &files {
            match std::fs::read_to_string(path) {
                Ok(source) => loaded.push(LoadedFile::new(path, source, self.iterations)),
                Err(e) => eprintln!("Error profiling {}: read error: {e}", path.display()),
            }
        }
        let mut once = |f: &mut LoadedFile| {
            if f.failed {
                return;
            }
            if let Err(err) = f.iterate(mode, &mut doc_arena, warm.as_mut()) {
                eprintln!("Error profiling {}: {err}", f.path.display());
                f.failed = true;
                // A failed iteration bails before its in-loop reset.
                doc_arena.reset();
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
        results.extend(loaded.into_iter().filter_map(LoadedFile::into_result));

        if results.is_empty() {
            eprintln!("No files profiled successfully.");
            return Ok(());
        }

        // Sort by total time descending — slowest files first
        results.sort_by(|a, b| {
            b.total_us
                .partial_cmp(&a.total_us)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // Only a format has a doc build and a render to tell apart.
        let phases = tsv_lang::phase_timing::ENABLED && matches!(mode, Mode::Format);
        if self.json {
            print_json(&results, self.iterations, self.sweep, skipped, phases);
        } else {
            print_table(&results, self.iterations, self.sweep, skipped);
            if phases {
                print_phases(&results);
            }
        }

        // Session perf counters, when built with `--features _internal_census` (no-op otherwise).
        tsv_lang::census::report();

        // Peak resident set (VmHWM), printed once — the checker's memory anchor.
        if self.bind {
            #[expect(clippy::cast_precision_loss)]
            match read_vm_hwm_kb() {
                Some(kb) => eprintln!("peak RSS (VmHWM): {:.1} MiB", kb as f64 / 1024.0),
                None => eprintln!("peak RSS (VmHWM): unavailable"),
            }
            eprintln!("(the `format` column is parse->bind time)");
            if self.flow_stats {
                print_flow_stats(&results);
            }
        }
        if self.strip {
            eprintln!(
                "(the `format` column is the strip's walk + blank — its time less the parse's; \
                 `total` is the whole strip)"
            );
        }

        Ok(())
    }
}

/// Sum and print the deterministic flow-construction counters (`--flow-stats`)
/// — the standing density / dead-label anchors, machine-invariant unlike wall.
#[expect(clippy::cast_precision_loss)]
fn print_flow_stats(results: &[FileResult]) {
    let sum = results
        .iter()
        .filter_map(|r| r.bind_stats)
        .fold(BindStats::default(), |a, s| BindStats {
            ast_nodes: a.ast_nodes + s.ast_nodes,
            flow_nodes: a.flow_nodes + s.flow_nodes,
            branch_labels: a.branch_labels + s.branch_labels,
            dead_labels: a.dead_labels + s.dead_labels,
        });
    let density = if sum.ast_nodes > 0 {
        sum.flow_nodes as f64 / sum.ast_nodes as f64
    } else {
        0.0
    };
    let dead_fraction = if sum.branch_labels > 0 {
        sum.dead_labels as f64 / sum.branch_labels as f64
    } else {
        0.0
    };
    eprintln!(
        "flow stats: {} AST nodes, {} flow nodes (density {density:.3}), {} branch labels ({} dead, fraction {dead_fraction:.3})",
        sum.ast_nodes, sum.flow_nodes, sum.branch_labels, sum.dead_labels
    );
}

/// Deterministic per-file flow-construction counters from one bind iteration
/// (identical across iterations — construction is pure).
#[derive(Clone, Copy, Default)]
struct BindStats {
    ast_nodes: u64,
    flow_nodes: u64,
    branch_labels: u64,
    dead_labels: u64,
}

/// Peak resident set size in KiB from `/proc/self/status` (`VmHWM`), or `None`
/// off Linux / when the field is absent.
fn read_vm_hwm_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

/// What the second timed column measures.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    /// The shipped format path.
    Format,
    /// `tsv_check`'s lower + bind (`--bind`).
    Bind,
    /// The type strip less its parse (`--strip`).
    Strip,
}

/// Timing results for a single file
struct FileResult {
    path: PathBuf,
    size: usize,
    parser_type: ParserType,
    parse_us: f64,
    format_us: f64,
    /// The part of `format_us` spent rendering (zero unless built with
    /// `_internal_phase_timing`, and outside format mode).
    render_us: f64,
    total_us: f64,
    /// Flow-construction counters (`--bind` mode only; `None` in format mode).
    bind_stats: Option<BindStats>,
}

/// Aggregate timing over a set of file results (whole run or one language).
///
/// Exposes per-KB and per-file rates alongside wall totals — wall-clock
/// totals on a moving corpus carry no drift signal on their own (corpus
/// growth/shrink and machine state both move them), so the rates are the
/// portable numbers to compare across runs.
struct Aggregate {
    files: usize,
    size_bytes: usize,
    parse_us: f64,
    format_us: f64,
    render_us: f64,
}

impl Aggregate {
    fn from_results<'a>(results: impl Iterator<Item = &'a FileResult>) -> Self {
        let mut agg = Self {
            files: 0,
            size_bytes: 0,
            parse_us: 0.0,
            format_us: 0.0,
            render_us: 0.0,
        };
        for r in results {
            agg.files += 1;
            agg.size_bytes += r.size;
            agg.parse_us += r.parse_us;
            agg.format_us += r.format_us;
            agg.render_us += r.render_us;
        }
        agg
    }

    fn doc_build_us(&self) -> f64 {
        doc_build_us(self.format_us, self.render_us)
    }

    fn total_us(&self) -> f64 {
        self.parse_us + self.format_us
    }

    fn parse_pct(&self) -> f64 {
        let total = self.total_us();
        if total > 0.0 {
            self.parse_us / total * 100.0
        } else {
            0.0
        }
    }

    fn us_per_kb(&self, us: f64) -> f64 {
        us_per_kb(self.size_bytes, us)
    }

    #[expect(clippy::cast_precision_loss)]
    fn us_per_file(&self, us: f64) -> f64 {
        if self.files == 0 {
            return 0.0;
        }
        us / self.files as f64
    }
}

/// The doc build's share of a format: what the render leaves. Each input is a median, so a
/// render-dominated file can read a hair above its format; that floors at zero.
fn doc_build_us(format_us: f64, render_us: f64) -> f64 {
    (format_us - render_us).max(0.0)
}

#[expect(clippy::cast_precision_loss)]
pub(crate) fn us_per_kb(size_bytes: usize, us: f64) -> f64 {
    if size_bytes == 0 {
        return 0.0;
    }
    us / (size_bytes as f64 / 1024.0)
}

/// Per-language aggregates in fixed order, skipping absent languages.
fn lang_groups(results: &[FileResult]) -> Vec<(&'static str, Aggregate)> {
    [ParserType::TypeScript, ParserType::Svelte, ParserType::Css]
        .into_iter()
        .filter_map(|pt| {
            let agg = Aggregate::from_results(results.iter().filter(|r| r.parser_type == pt));
            (agg.files > 0).then(|| (lang_token(pt), agg))
        })
        .collect()
}

fn files_label(n: usize) -> String {
    if n == 1 {
        "(1 file)".to_string()
    } else {
        format!("({n} files)")
    }
}

/// One file under profile: its source, and each phase's time per iteration so far (reported
/// as medians).
///
/// The doc arena is shared across the whole run (see `run`); the owned
/// `tsv_*::format` entry would instead allocate and drop a fresh `DocArena`
/// inside the timed region — a per-call teardown (`drop_in_place<Vec<DocNode>>`)
/// no production hot path pays per file.
struct LoadedFile {
    path: PathBuf,
    source: String,
    parser_type: ParserType,
    parse_times: Vec<Duration>,
    format_times: Vec<Duration>,
    render_times: Vec<Duration>,
    bind_stats: Option<BindStats>,
    /// An iteration failed; the file takes no more and reports nothing.
    failed: bool,
}

impl LoadedFile {
    fn new(path: &Path, source: String, iterations: usize) -> Self {
        Self {
            path: path.to_path_buf(),
            parser_type: ParserType::from_extension(&path.to_string_lossy()),
            source,
            parse_times: Vec::with_capacity(iterations),
            format_times: Vec::with_capacity(iterations),
            render_times: Vec::with_capacity(iterations),
            bind_stats: None,
            failed: false,
        }
    }

    /// One iteration of `mode` over this file, its times pushed to the file's columns.
    fn iterate(
        &mut self,
        mode: Mode,
        doc_arena: &mut tsv_lang::doc::arena::DocArena,
        warm: Option<&mut WarmStores>,
    ) -> Result<(), String> {
        // Clears what a failed iteration left behind.
        let _ = tsv_lang::phase_timing::take_render_time();
        let source = &self.source;
        let (parse_dur, format_dur) = match mode {
            Mode::Bind => {
                let (parse_dur, format_dur, stats) = profile_bind_once(source)?;
                self.bind_stats = Some(stats); // deterministic — any iteration's copy
                (parse_dur, format_dur)
            }
            Mode::Strip => profile_strip_once(source)?,
            Mode::Format => profile_once(source, self.parser_type, doc_arena, warm)?,
        };
        self.parse_times.push(parse_dur);
        self.format_times.push(format_dur);
        self.render_times
            .push(tsv_lang::phase_timing::take_render_time());
        // Arena teardown outside the timed regions, mirroring how arena setup is
        // excluded: the timers isolate parse/format work proper.
        doc_arena.reset();
        Ok(())
    }

    /// The file's per-phase medians, or `None` when an iteration failed or none ran.
    fn into_result(mut self) -> Option<FileResult> {
        if self.failed || self.parse_times.is_empty() {
            return None;
        }
        self.parse_times.sort();
        self.format_times.sort();
        self.render_times.sort();
        let parse_us = median_us(&self.parse_times);
        let format_us = median_us(&self.format_times);
        Some(FileResult {
            size: self.source.len(),
            path: self.path,
            parser_type: self.parser_type,
            parse_us,
            format_us,
            render_us: median_us(&self.render_times),
            total_us: parse_us + format_us,
            bind_stats: self.bind_stats,
        })
    }
}

/// Run one parse + lower+bind iteration for TypeScript, returning
/// `(parse_duration, bind_duration, flow_counters)`. The bind phase runs the
/// `tsv_check` binder (SoA walk + symbol bind) over the parsed program.
fn profile_bind_once(source: &str) -> Result<(Duration, Duration, BindStats), String> {
    let t0 = Instant::now();
    let parsed = tsv_ts::__private::parse(source).map_err(|e| format!("parse error: {e:#}"))?;
    let parse_dur = t0.elapsed();

    let t1 = Instant::now();
    // Parse -> lower+bind (F0) -> flow graph (F1). The flow walk is the third
    // pass, so it belongs in the bind column the checker's perf anchor tracks.
    let bound = tsv_check::bind_file((&parsed).into(), source, tsv_check::FileId::ROOT);
    let flow = tsv_check::build_flow((&parsed).into(), source, &bound);
    let bind_dur = t1.elapsed();

    let stats = BindStats {
        ast_nodes: u64::from(bound.node_count),
        flow_nodes: u64::from(flow.graph.node_count()),
        branch_labels: u64::from(flow.stats.branch_labels),
        dead_labels: u64::from(flow.stats.dead_labels),
    };
    Ok((parse_dur, bind_dur, stats))
}

/// Whether `--strip` times `path`: TypeScript a module loader strips — `.ts` / `.mts` /
/// `.cts`, `.svelte.ts` included — and not a declaration file, which has no JS to strip to.
fn is_strippable(path: &str) -> bool {
    [".ts", ".mts", ".cts"]
        .iter()
        .any(|ext| path.ends_with(ext))
        && ![".d.ts", ".d.mts", ".d.cts"]
            .iter()
            .any(|ext| path.ends_with(ext))
}

/// Run one parse and one type strip of TypeScript, returning `(parse_duration,
/// strip_duration - parse_duration)`. `tsv_ts::strip` parses inside, so its walk + blank
/// is read as the difference; a refusal is timed like an output, since the walk ran.
fn profile_strip_once(source: &str) -> Result<(Duration, Duration), String> {
    let t0 = Instant::now();
    tsv_ts::__private::parse(source).map_err(|e| format!("parse error: {e:#}"))?;
    let parse_dur = t0.elapsed();

    let t1 = Instant::now();
    // stores sized for the source, as `tsv_ts::strip`'s and the parse column's are
    let result = tsv_ts::__private::strip_into(
        source,
        None,
        &mut tsv_ts::ast::AstStores::for_source(source.len()),
    );
    let strip_dur = t1.elapsed();
    if let Err(tsv_ts::StripError::Parse(e)) = result {
        return Err(format!("parse error: {e:#}"));
    }
    Ok((parse_dur, strip_dur.saturating_sub(parse_dur)))
}

/// Stores kept warm across files and iterations (`--warm`): a handle per language, each its
/// own crate's `WarmStores`, taken before the timed regions and parked after them, as the
/// CLI's `Formatter` keeps its stores in a slot it owns. A run warms the languages it meets.
#[derive(Default)]
pub(crate) struct WarmStores {
    pub(crate) ts: tsv_ts::__private::WarmStores,
    pub(crate) svelte: tsv_svelte::__private::WarmStores,
    pub(crate) css: tsv_css::__private::WarmStores,
}

/// Run one parse + format iteration, return (parse_duration, format_duration).
///
/// The shipped format path, phase for phase (each language crate's `format` and
/// `Formatter`, the bindings' `parse_format!`): fold the source's carriage returns, parse
/// the folded text through the language's `parse_folded` (TypeScript with no source type
/// named: the module grammar, retried as a script), and format it with `format_folded_in`.
/// The fold is timed in the parse column — it runs ahead of the parse, and its pass takes
/// the document's line verdict the format then reads instead of walking the source again.
/// With `warm` the parse goes into its language's warm stores (`parse_folded_into`), whose
/// take and park sit outside both timed regions; without it, into fresh stores.
///
/// The doc arena is caller-owned and reset between iterations (see `LoadedFile::iterate`);
/// setup/teardown stays outside both timed regions.
///
/// `examples/perf_ab.rs` (the `npm run perf:ab` driver) times these same phases in a
/// self-contained copy, so it compiles against older trees; a change to what is timed here
/// belongs there too.
fn profile_once(
    source: &str,
    parser_type: ParserType,
    doc_arena: &tsv_lang::doc::arena::DocArena,
    warm: Option<&mut WarmStores>,
) -> Result<(Duration, Duration), String> {
    match (parser_type, warm) {
        (ParserType::TypeScript, None) => time_phases(
            source,
            &mut (),
            |folded, ()| {
                tsv_ts::__private::parse_folded(folded, tsv_ts::__private::Reading::default())
            },
            |ast, folded, ()| tsv_ts::__private::format_folded_in(ast, folded, doc_arena),
        ),
        (ParserType::TypeScript, Some(warm)) => warm.ts.with(|stores| {
            time_phases(
                source,
                stores,
                |folded, stores| {
                    tsv_ts::__private::parse_folded_into(
                        folded,
                        tsv_ts::__private::Reading::default(),
                        stores,
                    )
                },
                |program, folded, stores| {
                    let parsed = tsv_ts::__private::parsed_ref(program, stores);
                    tsv_ts::__private::format_folded_in(parsed, folded, doc_arena)
                },
            )
        }),
        (ParserType::Svelte, None) => time_phases(
            source,
            &mut (),
            |folded, ()| tsv_svelte::__private::parse_folded(folded),
            |ast, folded, ()| tsv_svelte::__private::format_folded_in(ast, folded, doc_arena),
        ),
        (ParserType::Svelte, Some(warm)) => warm.svelte.with(|stores| {
            time_phases(
                source,
                stores,
                tsv_svelte::__private::parse_folded_into,
                |root, folded, stores| {
                    let parsed = tsv_svelte::__private::parsed_ref(root, stores);
                    tsv_svelte::__private::format_folded_in(parsed, folded, doc_arena)
                },
            )
        }),
        (ParserType::Css, None) => time_phases(
            source,
            &mut (),
            |folded, ()| tsv_css::__private::parse_folded(folded),
            |ast, folded, ()| tsv_css::__private::format_folded_in(ast, folded, doc_arena),
        ),
        (ParserType::Css, Some(warm)) => warm.css.with(|stores| {
            time_phases(
                source,
                stores,
                |folded, stores| tsv_css::__private::parse_folded_into(folded, stores),
                |stylesheet, folded, stores| {
                    let parsed = tsv_css::__private::parsed_ref(stylesheet, stores);
                    tsv_css::__private::format_folded_in(parsed, folded, doc_arena)
                },
            )
        }),
    }
}

/// The timed phases every language shares, warm or not: the fold and `parse` timed as the
/// parse, then `format` as the format. `state` is what both closures read — a language's warm
/// stores, or nothing — handed to each in turn so neither holds it across the other.
fn time_phases<S, P>(
    source: &str,
    state: &mut S,
    parse: impl FnOnce(&tsv_lang::printing::FoldedSource<'_>, &mut S) -> tsv_lang::Result<P>,
    format: impl FnOnce(&P, &tsv_lang::printing::FoldedSource<'_>, &S) -> String,
) -> Result<(Duration, Duration), String> {
    let t0 = Instant::now();
    let folded = tsv_lang::printing::normalize_carriage_returns(source);
    let ast = parse(&folded, state).map_err(|e| format!("parse error: {e:#}"))?;
    let parse_dur = t0.elapsed();

    let t1 = Instant::now();
    let _ = format(&ast, &folded, state);
    Ok((parse_dur, t1.elapsed()))
}

pub(crate) fn median_us(durations: &[Duration]) -> f64 {
    let len = durations.len();
    if len == 0 {
        return 0.0;
    }
    if len % 2 == 1 {
        duration_to_us(durations[len / 2])
    } else {
        let a = duration_to_us(durations[len / 2 - 1]);
        let b = duration_to_us(durations[len / 2]);
        f64::midpoint(a, b)
    }
}

fn duration_to_us(d: Duration) -> f64 {
    d.as_secs_f64() * 1_000_000.0
}

pub(crate) fn format_duration(us: f64) -> String {
    if us >= 1000.0 {
        format!("{:.2}ms", us / 1000.0)
    } else {
        format!("{us:.0}us")
    }
}

/// Format a corpus-file size for the profile table, BINARY (`KB` = 1024 B).
///
/// The deliberate exception to the decimal convention every other size in the repo
/// uses (the bench harness's tables, the publish scripts' `format_size`). This
/// command's headline metric is µs per KB — a rate whose divisor defines it — and
/// the recorded baselines in `docs/performance.md` were measured against a binary
/// KB, so redefining it here would shift every historical comparison without
/// changing a single measurement. These numbers never sit beside the harness's.
#[expect(clippy::cast_precision_loss)]
pub(crate) fn format_size(bytes: usize) -> String {
    if bytes >= 1024 {
        format!("{:.1}KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes}B")
    }
}

/// The SHORT lowercase token for a parser — `ts` / `svelte` / `css`.
///
/// ⚠️ **These three strings are not a display choice.** One definition rather than one per
/// consumer, because they play three roles at once and only one of them is cosmetic:
///
/// - a **report label** (`profile`, `json_profile`, `build_fanout_audit`),
/// - a **file extension** for a repro artifact (`fuzz --dump-dir`, `paren_audit --dump-dir` —
///   the whole TypeScript family dumps as `.ts`, which is what tsv parses it as),
/// - and the language field of a **committed ratchet key** (`width_audit_known.txt`, read back
///   by that audit's own `lang_from_bucket`).
///
/// So changing one of these strings silently rewrites what a committed snapshot's lines mean,
/// and a copy per consumer would be free to be "improved" alone; same reason [`is_ts_family`]
/// is shared. Distinct from `ParserType::name`, which is the long `--parser` CLI value
/// (`typescript`), deliberately not this.
pub(crate) fn lang_token(parser_type: ParserType) -> &'static str {
    match parser_type {
        ParserType::TypeScript => "ts",
        ParserType::Svelte => "svelte",
        ParserType::Css => "css",
    }
}

/// Cap on per-file table rows. Results are sorted slowest-first, so the cap
/// keeps the actionable head; a huge corpus (e.g. the 22K-file wpt harvest)
/// otherwise spends more of the run printing rows than profiling, polluting
/// perf-record boards taken over this command. Aggregates always cover every
/// file.
const MAX_TABLE_ROWS: usize = 200;

fn print_table(results: &[FileResult], iterations: usize, sweep: bool, skipped: usize) {
    let total = Aggregate::from_results(results.iter());
    let langs = lang_groups(results);
    let total_label = files_label(total.files);
    let shown = &results[..results.len().min(MAX_TABLE_ROWS)];

    // Calculate column widths
    let name_width = shown
        .iter()
        .map(|r| display_path(&r.path).len())
        .chain(std::iter::once(total_label.len()))
        .max()
        .unwrap_or(4)
        .max(8); // "per file"

    let row = |file: &str,
               lang: &str,
               size: &str,
               parse: &str,
               format: &str,
               total: &str,
               split: &str,
               rate: &str| {
        let line = format!(
            "{file:>name_width$}  {lang:>6}  {size:>7}  {parse:>10}  {format:>10}  {total:>10}  {split:>5}  {rate:>7}"
        );
        eprintln!("{}", line.trim_end());
    };

    row(
        "file", "lang", "size", "parse", "format", "total", "split", "us/KB",
    );
    row(
        "----", "----", "----", "-----", "------", "-----", "-----", "-----",
    );

    for r in shown {
        let parse_pct = if r.total_us > 0.0 {
            r.parse_us / r.total_us * 100.0
        } else {
            0.0
        };
        row(
            &display_path(&r.path),
            lang_token(r.parser_type),
            &format_size(r.size),
            &format_duration(r.parse_us),
            &format_duration(r.format_us),
            &format_duration(r.total_us),
            &format!("{parse_pct:.0}%"),
            &format!("{:.1}", us_per_kb(r.size, r.total_us)),
        );
    }
    if results.len() > shown.len() {
        eprintln!(
            "... {} more files not shown (slowest {} listed; totals cover all)",
            results.len() - shown.len(),
            shown.len()
        );
    }

    // Totals — per-language rows first (when mixed), then the grand total
    row("", "", "----", "-----", "------", "-----", "", "");
    if langs.len() > 1 {
        for (label, agg) in &langs {
            row(
                &files_label(agg.files),
                label,
                &format_size(agg.size_bytes),
                &format_duration(agg.parse_us),
                &format_duration(agg.format_us),
                &format_duration(agg.total_us()),
                &format!("{:.0}%", agg.parse_pct()),
                &format!("{:.1}", agg.us_per_kb(agg.total_us())),
            );
        }
    }
    row(
        &total_label,
        "",
        &format_size(total.size_bytes),
        &format_duration(total.parse_us),
        &format_duration(total.format_us),
        &format_duration(total.total_us()),
        &format!("{:.0}%", total.parse_pct()),
        &format!("{:.1}", total.us_per_kb(total.total_us())),
    );

    // Normalized rates — the portable metrics across corpus changes
    row(
        "per file",
        "",
        &format_size(total.size_bytes / total.files.max(1)),
        &format_duration(total.us_per_file(total.parse_us)),
        &format_duration(total.us_per_file(total.format_us)),
        &format_duration(total.us_per_file(total.total_us())),
        "",
        "",
    );
    row(
        "per KB",
        "",
        "",
        &format!("{:.1}us", total.us_per_kb(total.parse_us)),
        &format!("{:.1}us", total.us_per_kb(total.format_us)),
        &format!("{:.1}us", total.us_per_kb(total.total_us())),
        "",
        "",
    );

    eprintln!();
    let skip_msg = if skipped > 0 {
        format!(", {skipped} invalid skipped")
    } else {
        String::new()
    };
    let order = if sweep {
        "sweeps"
    } else {
        "each file repeated"
    };
    eprintln!("iterations: {iterations}, {order} (median shown{skip_msg})");
}

/// The format column split into doc build and render, per language and overall (a build
/// with `_internal_phase_timing`; the timers are inside the `format` column they split).
fn print_phases(results: &[FileResult]) {
    let row = |label: &str, agg: &Aggregate| {
        let share = |us: f64| {
            let total = agg.total_us();
            if total > 0.0 { us / total * 100.0 } else { 0.0 }
        };
        eprintln!(
            "{label:>6}  {:>10} {:>3.0}%  {:>10} {:>3.0}%  {:>10} {:>3.0}%",
            format_duration(agg.parse_us),
            share(agg.parse_us),
            format_duration(agg.doc_build_us()),
            share(agg.doc_build_us()),
            format_duration(agg.render_us),
            share(agg.render_us),
        );
    };
    eprintln!();
    eprintln!(
        "{:>6}  {:>15}  {:>15}  {:>15}",
        "phase", "parse", "doc build", "render"
    );
    for (label, agg) in &lang_groups(results) {
        row(label, agg);
    }
    row("all", &Aggregate::from_results(results.iter()));
}

fn print_json(
    results: &[FileResult],
    iterations: usize,
    sweep: bool,
    skipped: usize,
    phases: bool,
) {
    let total = Aggregate::from_results(results.iter());

    let files: Vec<serde_json::Value> = results
        .iter()
        .map(|r| {
            let mut file = serde_json::json!({
                "path": r.path.to_string_lossy(),
                "lang": lang_token(r.parser_type),
                "size_bytes": r.size,
                "parse_us": r.parse_us,
                "format_us": r.format_us,
                "total_us": r.total_us,
                "total_us_per_kb": us_per_kb(r.size, r.total_us),
            });
            if phases {
                file["doc_build_us"] = doc_build_us(r.format_us, r.render_us).into();
                file["render_us"] = r.render_us.into();
            }
            file
        })
        .collect();

    let langs: serde_json::Map<String, serde_json::Value> = lang_groups(results)
        .iter()
        .map(|(label, agg)| ((*label).to_string(), aggregate_json(agg, phases)))
        .collect();

    let output = serde_json::json!({
        "iterations": iterations,
        "sweep": sweep,
        "skipped": skipped,
        "files": files,
        "langs": langs,
        "totals": aggregate_json(&total, phases),
    });

    super::print_json_pretty(&output);
}

fn aggregate_json(agg: &Aggregate, phases: bool) -> serde_json::Value {
    let mut value = serde_json::json!({
        "files": agg.files,
        "size_bytes": agg.size_bytes,
        "parse_us": agg.parse_us,
        "format_us": agg.format_us,
        "total_us": agg.total_us(),
        "parse_pct": agg.parse_pct(),
        "parse_us_per_kb": agg.us_per_kb(agg.parse_us),
        "format_us_per_kb": agg.us_per_kb(agg.format_us),
        "total_us_per_kb": agg.us_per_kb(agg.total_us()),
        "parse_us_per_file": agg.us_per_file(agg.parse_us),
        "format_us_per_file": agg.us_per_file(agg.format_us),
        "total_us_per_file": agg.us_per_file(agg.total_us()),
    });
    if phases {
        value["doc_build_us"] = agg.doc_build_us().into();
        value["render_us"] = agg.render_us.into();
    }
    value
}

/// Shorten path for display (show last 3 components)
pub(crate) fn display_path(path: &Path) -> String {
    let components: Vec<_> = path.components().collect();
    if components.len() <= 3 {
        return path.to_string_lossy().to_string();
    }
    let last_3: PathBuf = components[components.len() - 3..].iter().collect();
    format!(".../{}", last_3.display())
}

/// Value at percentile `p` (0..=100) of a pre-sorted slice (nearest-rank); the default
/// value for an empty slice.
pub(crate) fn percentile<T: Copy + Default>(sorted: &[T], p: usize) -> T {
    if sorted.is_empty() {
        return T::default();
    }
    let idx = (p * (sorted.len() - 1) + 50) / 100;
    sorted[idx]
}

/// `count / total * 100`, guarding division by zero.
#[expect(clippy::cast_precision_loss)] // diagnostic counts stay well within f64 precision
pub(crate) fn pct(count: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        (count as f64 / total as f64) * 100.0
    }
}

/// Resolve CLI path args to profileable files of unqualified `"supported files"`
/// — the common case. See [`resolve_profile_files_named`] for the shape and for
/// the callers that keep a narrower subject.
///
/// # Errors
///
/// Returns [`CliError::Failed`] when no paths are given, path resolution fails,
/// or no supported files remain after filtering.
pub(crate) fn resolve_profile_files(
    paths: &[String],
    keep: impl Fn(&Path) -> bool,
) -> Result<(Vec<PathBuf>, usize), CliError> {
    // The extension list is rendered from the constant the walk actually filters on,
    // not restated — the hand-written version said "(.ts, .svelte, .css)" and had
    // drifted three extensions behind `is_supported_file`.
    let subject = format!(
        "supported files ({})",
        tsv_discover::formattable_extension_list(", ")
    );
    resolve_profile_files_named(paths, &subject, keep)
}

/// Resolve CLI path args to profileable files: `paths` (REQUIRED — a profiler has
/// no default corpus, unlike [`resolve_seed_files_named`]) through
/// [`resolve_files`], then `keep`, empty-is-error. `input_invalid_*` fixtures
/// (expected to fail parsing) are then filtered out and returned as a skip count
/// the caller reports.
///
/// The profiling-side twin of [`resolve_seed_files_named`], down to the `subject`
/// noun and the `keep` polarity — the two share [`resolve_and_keep`], and reading
/// the same way matters more than the two lines it saves: two resolvers whose
/// filter arguments mean opposite things (`keep` here, `excluded` there) is the
/// trap.
///
/// # Errors
///
/// Returns [`CliError::Failed`] when no paths are given, path resolution fails,
/// or no `subject` files remain after filtering.
pub(crate) fn resolve_profile_files_named(
    paths: &[String],
    subject: &str,
    keep: impl Fn(&Path) -> bool,
) -> Result<(Vec<PathBuf>, usize), CliError> {
    if paths.is_empty() {
        eprintln!("Error: No files provided. Use file paths, directories, or glob patterns.");
        return Err(CliError::Failed);
    }
    let mut files = resolve_and_keep(paths, subject, keep, is_pruned_dir)?;
    let total = files.len();
    files.retain(|p| !is_input_invalid_fixture(p));
    let skipped = total - files.len();
    Ok((files, skipped))
}

/// Whether a fixture file is an intentionally-invalid `input_invalid_*` fixture — one that must
/// fail to parse, so every corpus-walking audit skips it (it never reaches the property under
/// test). The single definition of the check the audits share, so a policy change (a renamed
/// prefix, a stricter match) is made once rather than at every command that walks the tree.
pub(crate) fn is_input_invalid_fixture(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("input_invalid"))
}

/// Whether a file is in the **TypeScript family** — `.ts` / `.mts` / `.cts` / `.js` /
/// `.mjs` / `.cjs`, all of which tsv parses as TypeScript (`.svelte.ts` included: its
/// extension is `ts`). The subject filter the audits whose property is JS-only pass to
/// [`resolve_seed_files_named`] — `binding_audit`, `neutrality_audit`,
/// `canonicalize_audit`.
///
/// One definition rather than one per audit, since three spellings of the same set
/// drift: a `name.ends_with(".ts")` spelling disagrees with this one on a bare
/// `.ts` dotfile (a stem, not an extension). Same reason
/// [`is_input_invalid_fixture`] is shared.
pub(crate) fn is_ts_family(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("ts" | "js" | "mts" | "cts" | "mjs" | "cjs")
    )
}

/// Whether a file is a Svelte **component** — the subject filter of the audits whose
/// property is a template's (`authoring_audit`, `render_audit`).
///
/// A `.svelte.ts` / `.svelte.js` rune module is excluded for free: its extension is
/// `ts` / `js`, so it is [`is_ts_family`] instead. An explicit `!ends_with(".svelte.ts")`
/// beside this test is therefore dead, which is what one caller carried.
pub(crate) fn is_svelte(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("svelte")
}

/// Resolve an audit's seed corpus of unfiltered `"seed files"` — the common case.
/// See [`resolve_seed_files_named`] for the shape and for the audits that keep a
/// narrower subject.
///
/// # Errors
///
/// Returns [`CliError::Failed`] (after a user-facing message) when a path fails to resolve or
/// no seed files are found.
pub(crate) fn resolve_seed_files(
    arg_paths: &[String],
    limit: usize,
) -> Result<Vec<PathBuf>, CliError> {
    resolve_seed_files_named(arg_paths, limit, "seed files", |_| true)
}

/// Resolve an audit's seed corpus: the positional `paths` (defaulting to
/// `tests/fixtures` when empty — the corpus the audits' snapshots describe), through
/// [`resolve_files`], then `keep`, then `limit` (`0` = unlimited).
///
/// **An empty result is an error at every scope** — a gate over zero files proves nothing,
/// and it is the one vacuity a run can be sure of without a pinned count (the scope-relative
/// half of the guard; see `audit::vacuity::check_graded_nonzero`, which floors the audits whose
/// headline denominator can still collapse to zero *below* a non-empty resolution).
///
/// `subject` names the resolved thing in that message, and `keep` is the audit's own
/// subject filter — an audit that scans only `.svelte`, only the TypeScript family, or only
/// non-`input_invalid_*` inputs reports "no .svelte files found" rather than a flattened
/// "no seed files found", and reports it against the set it will actually scan rather than
/// against the raw walk. Every corpus-walking audit resolves here, so the default corpus,
/// the resolution failure, the limit, and the empty-is-an-error rule have one definition
/// — the way [`is_input_invalid_fixture`] is shared above, and which is why this carries no
/// `_internal_comment_check` gate: seed resolution is corpus plumbing, not instrumentation.
///
/// # Errors
///
/// Returns [`CliError::Failed`] (after a user-facing message) when a path fails to resolve or
/// no `subject` files remain.
pub(crate) fn resolve_seed_files_named(
    arg_paths: &[String],
    limit: usize,
    subject: &str,
    keep: impl Fn(&Path) -> bool,
) -> Result<Vec<PathBuf>, CliError> {
    let paths: Vec<String> = if arg_paths.is_empty() {
        vec!["tests/fixtures".to_string()]
    } else {
        arg_paths.to_vec()
    };
    let mut files = resolve_and_keep(&paths, subject, keep, is_pruned_dir)?;
    // After the empty check, never before: `0` means unlimited, so a positive limit
    // cannot empty a non-empty set and the order is unobservable — stated so a future
    // reader doesn't "fix" it into a truncate that can produce the vacuity above.
    if limit > 0 {
        files.truncate(limit);
    }
    Ok(files)
}

/// The seed files of the installed package trees `arg_paths` name, for an audit whose
/// subject is the code packages ship (`fuzz --packages`): [`resolve_seed_files`]'s rules
/// and limit, but the walk enters what every other corpus walk prunes as dependencies and
/// build output (`node_modules`, `dist`, `build`, `target`), where a package's code lives,
/// pruning only [`is_pruned_package_dir`]'s. No default corpus: the paths are required.
///
/// # Errors
///
/// Returns [`CliError::Failed`] (after a user-facing message) when no paths are given, a
/// path fails to resolve, or no seed files remain.
pub(crate) fn resolve_package_seed_files(
    arg_paths: &[String],
    limit: usize,
) -> Result<Vec<PathBuf>, CliError> {
    if arg_paths.is_empty() {
        eprintln!("Error: no package trees given (pass a `node_modules` directory)");
        return Err(CliError::Failed);
    }
    let mut files = resolve_and_keep(arg_paths, "seed files", |_| true, is_pruned_package_dir)?;
    if limit > 0 {
        files.truncate(limit);
    }
    Ok(files)
}

/// The resolution body the `resolve_*_files_named` pair and [`resolve_package_seed_files`]
/// share: [`resolve_files`] pruning by `prune`, then
/// the caller's subject filter, then **empty-is-an-error** — one definition of the
/// walk failure, the subject-named vacuity message, and which of the two comes
/// first. Not public: the two wrappers differ in what precedes it (a default corpus
/// vs a required-paths check) and what follows (a limit vs an `input_invalid_*`
/// split), and those are the parts worth reading at each call.
///
/// # Errors
///
/// Returns [`CliError::Failed`] (after a user-facing message) when a path fails to
/// resolve or no `subject` files remain.
fn resolve_and_keep(
    paths: &[String],
    subject: &str,
    keep: impl Fn(&Path) -> bool,
    prune: fn(&str) -> bool,
) -> Result<Vec<PathBuf>, CliError> {
    let mut files = match resolve_files(paths, prune) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Error: {e}");
            return Err(CliError::Failed);
        }
    };
    files.retain(|p| keep(p));
    if files.is_empty() {
        eprintln!("Error: no {subject} found (searched {paths:?})");
        return Err(CliError::Failed);
    }
    Ok(files)
}

/// Resolve paths to files, expanding directories, each directory walk and glob expansion
/// pruning the child directories `prune` names. The **one** directory walk behind every
/// corpus-walking command — the profilers and the audits' seed resolution
/// ([`resolve_seed_files_named`], pruning [`is_pruned_dir`]'s; [`resolve_package_seed_files`],
/// pruning [`is_pruned_package_dir`]'s) — and the glob expansion below.
fn resolve_files(paths: &[String], prune: fn(&str) -> bool) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for path_str in paths {
        let path = PathBuf::from(path_str);
        if path.is_dir() {
            collect_files_recursive(&path, &mut files, prune);
        } else if path.is_file() {
            if is_supported_file(&path) {
                files.push(path);
            }
        } else {
            // Try as glob pattern
            let matched = glob_files(path_str, prune);
            if matched.is_empty() {
                return Err(format!("No files found matching: {path_str}"));
            }
            files.extend(matched);
        }
    }
    // Byte-order sort: `PathBuf`'s component-wise `Ord` re-walks `Components`
    // per compare, which dominates the non-measured tail of a huge-corpus run
    // (tens of thousands of harvest files) and dilutes perf-record boards.
    // OS-string bytes give the same determinism and dedup adjacency.
    files.sort_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
    files.dedup();
    Ok(files)
}

fn collect_files_recursive(dir: &Path, files: &mut Vec<PathBuf>, prune: fn(&str) -> bool) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().and_then(|n| n.to_str()).is_none_or(prune) {
                continue;
            }
            collect_files_recursive(&path, files, prune);
        } else if is_supported_file(&path) {
            files.push(path);
        }
    }
}

/// Whether a corpus walk prunes a child directory, in `tsv_discover`'s vocabulary: the
/// [safety nets](tsv_discover::SAFETY_NET_DIRS) plus the build-output heuristic
/// ([hidden dirs and `dist`/`build`/`target`](tsv_discover::HEURISTIC_DIRS)).
///
/// The single prune policy for **every** source-corpus walk in `tsv_debug` — this one (the
/// seed resolution the profiling commands, the audits and `compile_fuzz` share),
/// `compile_corpus_compare`'s, and `lex_diff`'s. A walk that prunes nothing recurses into
/// `node_modules` and `.git` when pointed at a real repo. Walks over *structured* corpora
/// with their own layout rules (the fixture trees, test262, the tsgo cases) are a different
/// question and keep their own traversal.
///
/// Ignore FILES are deliberately not consulted, which is why this is not
/// `tsv_discover::classify_dir`: the root `.formatignore` prunes `tests/fixtures/`
/// and `tests/fixtures_compile/` — the fixture trees are data, not format fixed
/// points — so a walk honoring them would resolve the audits' own default corpus to
/// nothing. Equivalently, this is `classify_dir` against an empty `IgnoreStack`,
/// which leaves the heuristic unconditionally active: the conservative reading for a
/// tool pointed at arbitrary real repos, where a project's own `.gitignore` would
/// otherwise decide `dist`/`build`.
pub(crate) fn is_pruned_dir(name: &str) -> bool {
    tsv_discover::is_safety_net(name)
        || name.starts_with('.')
        || tsv_discover::HEURISTIC_DIRS.contains(&name)
}

/// Whether a walk over installed package trees ([`resolve_package_seed_files`]) prunes a
/// child directory: the version-control [safety nets](tsv_discover::SAFETY_NET_DIRS) and
/// hidden directories (`.bin`'s links, a package's `.github`), never `node_modules` or the
/// build-output names, which hold the code a package ships.
pub(crate) fn is_pruned_package_dir(name: &str) -> bool {
    (tsv_discover::is_safety_net(name) && name != "node_modules") || name.starts_with('.')
}

/// Whether a file is in scope for a corpus walk — the same
/// [extension set](tsv_discover::FORMATTABLE_EXTENSIONS) `tsv format`'s own discovery
/// uses, so an audit's corpus is the set the production formatter would process
/// rather than a hand-mirrored list beside it.
fn is_supported_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(tsv_discover::is_formattable)
}

/// Simple glob expansion (handles patterns like tests/fixtures/**/input.ts)
fn glob_files(pattern: &str, prune: fn(&str) -> bool) -> Vec<PathBuf> {
    // Use a simple approach: split at the first wildcard, list the directory, filter
    // For more complex globs, the user can pipe through find
    if !pattern.contains('*') {
        return Vec::new();
    }

    // Find the base directory (everything before the first *)
    let parts: Vec<&str> = pattern.splitn(2, '*').collect();
    let base = if parts[0].is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(parts[0].trim_end_matches('/'))
    };

    if !base.is_dir() {
        return Vec::new();
    }

    // Collect all files under base and filter by the full pattern suffix
    let suffix = if parts.len() > 1 {
        parts[1].trim_start_matches('*').trim_start_matches('/')
    } else {
        ""
    };

    let mut files = Vec::new();
    collect_files_recursive(&base, &mut files, prune);

    // Filter by suffix if present
    if !suffix.is_empty() {
        files.retain(|f| f.to_string_lossy().ends_with(suffix));
    }

    files
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The package walk enters `node_modules` and the build-output names, a package's own
    /// `node_modules` and `dist` among them, and prunes version-control and hidden
    /// directories; the source walk prunes all of those but the root it is given.
    #[test]
    fn the_package_walk_enters_what_the_source_walk_prunes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("node_modules");
        for file in [
            "p/index.js",
            "p/dist/a.mjs",
            "p/build/b.ts",
            "p/node_modules/q/c.js",
            "p/.bin/d.js",
            "p/.git/e.js",
            "p/README.md",
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let named = |files: Vec<PathBuf>| -> Vec<String> {
            files
                .iter()
                .map(|f| {
                    f.strip_prefix(&root)
                        .unwrap()
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("/")
                })
                .collect()
        };
        let paths = [root.to_string_lossy().into_owned()];
        assert_eq!(
            named(resolve_package_seed_files(&paths, 0).unwrap()),
            [
                "p/build/b.ts",
                "p/dist/a.mjs",
                "p/index.js",
                "p/node_modules/q/c.js"
            ]
        );
        assert_eq!(
            named(resolve_seed_files(&paths, 0).unwrap()),
            ["p/index.js"]
        );
        assert_eq!(resolve_package_seed_files(&[], 0), Err(CliError::Failed));
    }

    #[test]
    fn resolve_profile_files_no_paths_fails() {
        // The missing-arg path: no positionals → the "No files provided" failure.
        assert_eq!(
            resolve_profile_files(&[], |_| true).err(),
            Some(CliError::Failed)
        );
    }

    #[test]
    fn pruned_dirs_are_the_discovery_policy() {
        // The walk's prune set is `tsv_discover`'s, not a hand-mirrored list: the
        // safety nets (including the VCS dirs neither hand-rolled walker had) plus
        // the build-output heuristic.
        for name in tsv_discover::SAFETY_NET_DIRS {
            assert!(is_pruned_dir(name), "safety net not pruned: {name}");
        }
        for name in tsv_discover::HEURISTIC_DIRS {
            assert!(is_pruned_dir(name), "build-output dir not pruned: {name}");
        }
        assert!(is_pruned_dir(".svelte-kit"), "hidden dir not pruned");
        assert!(!is_pruned_dir("src"));
        assert!(!is_pruned_dir("tests"));
    }

    #[test]
    fn subject_predicates_read_extensions_not_suffixes() {
        // `.svelte.ts` / `.svelte.js` rune modules are TS-family, not components —
        // the reason `is_svelte` needs no explicit `!ends_with(".svelte.ts")` clause.
        assert!(is_svelte(Path::new("Foo.svelte")));
        assert!(!is_svelte(Path::new("foo.svelte.ts")));
        assert!(!is_svelte(Path::new("foo.ts")));
        assert!(is_ts_family(Path::new("foo.svelte.ts")));
        assert!(is_ts_family(Path::new("foo.mjs")));
        assert!(!is_ts_family(Path::new("Foo.svelte")));
        // The whole point of one definition: a bare dotfile is a STEM with no
        // extension, so neither predicate claims it. The `ends_with(".svelte")` /
        // `ends_with(".ts")` spellings these replaced all answered `true` here.
        assert!(!is_svelte(Path::new(".svelte")));
        assert!(!is_ts_family(Path::new(".ts")));
    }

    #[test]
    fn resolve_seed_files_named_reports_its_subject() {
        // The filtered-to-empty path: the message names the subject, not the raw walk.
        assert_eq!(
            resolve_seed_files_named(&["tests/fixtures".to_string()], 0, ".svelte files", |_| {
                false
            })
            .err(),
            Some(CliError::Failed)
        );
    }
}
