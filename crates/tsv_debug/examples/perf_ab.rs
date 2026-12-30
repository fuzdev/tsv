//! The measuring driver behind `npm run perf:ab` (`scripts/perf_ab.ts`): one language of a
//! corpus, timed phase for phase the way `tsv_debug profile` times it, printed as one JSON line.
//!
//! **Why an example and not a `profile` flag.** An A/B builds this file into BOTH trees — the
//! candidate and an older base ref, which may be a release tag. The task copies the current
//! checkout's copy over each snapshot before building, so both sides run the same measuring
//! code and only the measured libraries differ. That only works for a file that compiles
//! against an old tree unchanged: an example is discovered by cargo with no manifest or
//! subcommand registration to patch, and this one reads nothing but the language crates' hidden
//! entry points, through its `api` module (below): the folded parse (`parse_folded_into`, into
//! stores kept warm by each language crate's `__private::WarmStores`),
//! the format (`format_folded_in`, through `parsed_ref` beside the stores), the
//! carriage-return fold and `DocArena`.
//! `profile` itself could not be overlaid — it carries every mode the subcommand grew since.
//! A base tree that lacks one of those entry points fails the build, loudly.
//!
//! **One driver, one `api` module per entry-point generation.** The calls this driver makes sit
//! in an `api` module, and everything else — the walk, the timing, the statistics — is shared.
//! The task builds it only against trees with the parse stores (0.9.0 and later; it refuses an
//! older side before it builds, `DRIVER_APIS` in the task). When a change moves an entry point
//! the driver calls, what differs of the module (an item, or the whole module) stays as an older
//! generation's arm under a new `perf_ab_api` cfg value (the task passes it to this example's own
//! compilation, `cargo rustc … -- --cfg`, after probing the side's tree for it, and the workspace's
//! `check-cfg` declares it), and the unmarked arm takes the new calls.
//!
//! The `api` module parses every language into warm stores through a handle of the language's
//! own crate (`tsv_ts`, `tsv_svelte` and `tsv_css` each have a `__private::WarmStores`), which
//! takes them from the previous iteration before the timed regions and parks them after, as the
//! CLI's `Formatter` keeps them in a slot it owns; it names no store type and no lifetime, so its
//! text stays the same while the stores change beneath the handles. A Svelte document's handle
//! holds its own half, a TypeScript half and a CSS half.
//!
//! Usage: `perf_ab <corpus-dir> --lang ts|svelte|css --iterations N [--parse-only]`.
//!
//! - The phases are `profile`'s format mode: the fold and the parse in the parse column, the
//!   format in the format column; one `DocArena` and the warm stores
//!   reused across every file and iteration, reset or parked between them outside the timed
//!   regions.
//! - The file set is `profile`'s directory walk (the discovery prune policy, the formattable
//!   extensions, `input_invalid_*` dropped), filtered to the files `--lang` parses with. `ts`
//!   reads every one of them as TypeScript, the JS files too, so both sides of an A/B read a
//!   file with one grammar whatever each tree makes of its extension.
//! - `--parse-only` skips the format, so an `instructions:u` count around this process splits by
//!   phase (format = full − parse-only); `--iterations 0` reads the files and times nothing,
//!   which is the run's fixed cost.
//!
//! - The doc-arena reset and the stores' take and park sit outside the timed regions (as in
//!   `profile`, whose wall numbers this matches), but inside the process an `instructions:u`
//!   count covers — so the instruction column carries them and the wall column does not. The
//!   take and park land in parse = parse-only − fixed. The `DocArena` reset runs after every
//!   iteration, `--parse-only` included, so its own fixed cost (the clears, the prelude's
//!   re-seed) lands in parse too, and format = full − parse-only carries only what a
//!   format's doc leaves it to clear. Excluding them from a process-level count is not
//!   possible, and timing them would part the wall column from `profile`'s; a change that moves
//!   work into or out of a reset shows in the instruction column alone.
//! - Formatting has no error channel; a formatter panic aborts this process (the release
//!   profile's `panic = "abort"`), which the task reports as a harness failure. The output is
//!   kept (`black_box`) and its length summed, so a run whose formatted output changes between
//!   runs of one binary is caught as nondeterministic.
//!
//! Output (stdout): `{"lang","files","bytes","errors","iterations","parse_us","format_us",
//! "output_bytes","collections"}` — the per-file medians summed over the language, in microseconds,
//! and the formatted bytes of each file's first iteration, summed. A file that fails to parse is
//! counted in `errors` and left out of the sums. `collections` holds the same sums split by the
//! directory directly under the corpus a file is in: `[{"name","files","bytes","parse_us",
//! "format_us"}]`, a file directly under the corpus in `.`. The split adds up medians already
//! taken, after a file's last iteration: outside the timed regions, and once a file whatever the
//! iteration count, so in an instruction count it is part of the fixed cost.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use tsv_cli::cli::input::ParserType;
use tsv_lang::doc::arena::DocArena;
use tsv_lang::printing::{FoldedSource, normalize_carriage_returns};

struct Args {
    corpus: PathBuf,
    parser_type: ParserType,
    iterations: usize,
    parse_only: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut corpus = None;
    let mut parser_type = None;
    let mut iterations = 10;
    let mut parse_only = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lang" => {
                parser_type = Some(match args.next().as_deref() {
                    Some("ts") => ParserType::TypeScript,
                    Some("svelte") => ParserType::Svelte,
                    Some("css") => ParserType::Css,
                    other => return Err(format!("--lang takes ts|svelte|css, got {other:?}")),
                });
            }
            "--iterations" => {
                let value = args.next().ok_or("--iterations takes a count")?;
                iterations = value
                    .parse()
                    .map_err(|e| format!("--iterations {value}: {e}"))?;
            }
            "--parse-only" => parse_only = true,
            _ if arg.starts_with("--") => return Err(format!("unknown flag {arg}")),
            _ if corpus.is_none() => corpus = Some(PathBuf::from(arg)),
            _ => return Err(format!("unexpected argument {arg}")),
        }
    }
    Ok(Args {
        corpus: corpus.ok_or("missing <corpus-dir>")?,
        parser_type: parser_type.ok_or("missing --lang")?,
        iterations,
        parse_only,
    })
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(args) => args,
        Err(message) => {
            eprintln!(
                "perf_ab: {message}\nusage: perf_ab <corpus-dir> --lang ts|svelte|css --iterations N [--parse-only]"
            );
            return ExitCode::from(2);
        }
    };
    if !args.corpus.is_dir() {
        eprintln!(
            "perf_ab: corpus is not a directory: {}",
            args.corpus.display()
        );
        return ExitCode::from(2);
    }
    // The stack reservation every tsv binary states — a deep real file must not overflow here
    // when it formats fine through `profile`.
    tsv_cli::cli::stack::run_on_sized_stack(move || run(&args))
}

/// The parser for a file of the walk, from its extension. Spelled here rather than asked of
/// `tsv_cli`, whose helper for it differs between the trees this file compiles against.
fn parser_of(path: &Path) -> ParserType {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) if extension.eq_ignore_ascii_case("svelte") => ParserType::Svelte,
        Some(extension) if extension.eq_ignore_ascii_case("css") => ParserType::Css,
        _ => ParserType::TypeScript,
    }
}

fn run(args: &Args) -> ExitCode {
    let mut files = Vec::new();
    collect_files(&args.corpus, &mut files);
    files.sort_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
    files.retain(|p| {
        !p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("input_invalid"))
            && parser_of(p) == args.parser_type
    });

    let (mut collections, collection_of) = collections_of(&args.corpus, &files);

    let mut doc_arena = DocArena::new();
    let mut warm = api::Warm::default();
    let mut ok_files = 0usize;
    let mut bytes = 0usize;
    let mut errors = 0usize;
    let mut parse_us = 0.0;
    let mut format_us = 0.0;
    let mut output_bytes = 0usize;
    let mut parse_times = Vec::with_capacity(args.iterations);
    let mut format_times = Vec::with_capacity(args.iterations);

    for (path, &collection) in files.iter().zip(&collection_of) {
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(e) => {
                eprintln!("perf_ab: read error {}: {e}", path.display());
                errors += 1;
                continue;
            }
        };
        parse_times.clear();
        format_times.clear();
        let mut failed = false;
        let mut file_output_bytes = 0;
        for iteration in 0..args.iterations {
            let timed = time_once(
                &source,
                args.parser_type,
                args.parse_only,
                &doc_arena,
                &mut warm,
            );
            // Teardown outside the timed regions, as `profile` does.
            doc_arena.reset();
            match timed {
                Ok((parse, format, output_len)) => {
                    if iteration == 0 {
                        file_output_bytes = output_len;
                    }
                    parse_times.push(parse);
                    format_times.push(format);
                }
                Err(e) => {
                    eprintln!("perf_ab: {}: {e}", path.display());
                    failed = true;
                    break;
                }
            }
        }
        if failed {
            errors += 1;
            continue;
        }
        ok_files += 1;
        bytes += source.len();
        output_bytes += file_output_bytes;
        let file_parse_us = median_us(&mut parse_times);
        let file_format_us = median_us(&mut format_times);
        parse_us += file_parse_us;
        format_us += file_format_us;
        let collection = &mut collections[collection];
        collection.files += 1;
        collection.bytes += source.len();
        collection.parse_us += file_parse_us;
        collection.format_us += file_format_us;
    }

    let lang = match args.parser_type {
        ParserType::TypeScript => "ts",
        ParserType::Svelte => "svelte",
        ParserType::Css => "css",
    };
    println!(
        "{{\"lang\":\"{lang}\",\"files\":{ok_files},\"bytes\":{bytes},\"errors\":{errors},\"iterations\":{},\"parse_us\":{parse_us},\"format_us\":{format_us},\"output_bytes\":{output_bytes},\"collections\":{}}}",
        args.iterations,
        collections_json(&collections)
    );
    ExitCode::SUCCESS
}

/// One iteration of `profile`'s format mode, in the language `parser_type` names, through the
/// entry points of the tree this driver is built against (the `api` module).
fn time_once(
    source: &str,
    parser_type: ParserType,
    parse_only: bool,
    doc_arena: &DocArena,
    warm: &mut api::Warm,
) -> Timed {
    match parser_type {
        ParserType::TypeScript => api::ts(source, parse_only, doc_arena, warm),
        ParserType::Svelte => api::svelte(source, parse_only, doc_arena, warm),
        ParserType::Css => api::css(source, parse_only, doc_arena, warm),
    }
}

/// One iteration's parse and format walls and the formatted length (both zero under
/// `--parse-only`), or why the file failed.
type Timed = Result<(Duration, Duration, usize), String>;

/// The timed phases every language shares: the fold and `parse` timed as
/// the parse, then `format` (skipped under `parse_only`) as the format. `state` is what both
/// closures read — the warm stores — handed to each in turn so neither holds
/// it across the other.
fn time_phases<S, P>(
    source: &str,
    parse_only: bool,
    state: &mut S,
    parse: impl FnOnce(&FoldedSource<'_>, &mut S) -> Result<P, tsv_lang::Error>,
    format: impl FnOnce(&P, &FoldedSource<'_>, &S) -> String,
) -> Timed {
    let t0 = Instant::now();
    let folded = normalize_carriage_returns(source);
    let ast = parse(&folded, state).map_err(|e| format!("parse error: {e}"))?;
    let parse = t0.elapsed();
    if parse_only {
        return Ok((parse, Duration::ZERO, 0));
    }
    let t1 = Instant::now();
    let len = formatted_len(format(&ast, &folded, state));
    Ok((parse, t1.elapsed(), len))
}

/// The entry points of the trees this driver measures (module doc).
///
/// `Warm` is what it keeps across files and iterations: the parked stores, taken before the
/// timed regions and parked after them.
mod api {
    use super::{Timed, time_phases};
    use tsv_lang::doc::arena::DocArena;

    /// How the TypeScript parse is asked to read: TypeScript, with no goal named.
    #[cfg(not(perf_ab_api = "goal_option"))]
    const TS_READING: tsv_ts::__private::Reading = tsv_ts::__private::Reading::ts(None);
    /// The same, in a tree whose parse takes the goal alone.
    #[cfg(perf_ab_api = "goal_option")]
    const TS_READING: Option<tsv_ts::Goal> = None;

    /// The stores parked between iterations, rewound: a handle per language, each its own
    /// crate's. A run parses one language, so it warms one of them.
    #[derive(Default)]
    pub(super) struct Warm {
        ts: tsv_ts::__private::WarmStores,
        svelte: tsv_svelte::__private::WarmStores,
        css: tsv_css::__private::WarmStores,
    }

    pub(super) fn ts(
        source: &str,
        parse_only: bool,
        doc_arena: &DocArena,
        warm: &mut Warm,
    ) -> Timed {
        warm.ts.with(|stores| {
            time_phases(
                source,
                parse_only,
                stores,
                |folded, stores| tsv_ts::__private::parse_folded_into(folded, TS_READING, stores),
                |program, folded, stores| {
                    let parsed = tsv_ts::__private::parsed_ref(program, stores);
                    tsv_ts::__private::format_folded_in(parsed, folded, doc_arena)
                },
            )
        })
    }

    pub(super) fn svelte(
        source: &str,
        parse_only: bool,
        doc_arena: &DocArena,
        warm: &mut Warm,
    ) -> Timed {
        warm.svelte.with(|stores| {
            time_phases(
                source,
                parse_only,
                stores,
                tsv_svelte::__private::parse_folded_into,
                |root, folded, stores| {
                    let parsed = tsv_svelte::__private::parsed_ref(root, stores);
                    tsv_svelte::__private::format_folded_in(parsed, folded, doc_arena)
                },
            )
        })
    }

    pub(super) fn css(
        source: &str,
        parse_only: bool,
        doc_arena: &DocArena,
        warm: &mut Warm,
    ) -> Timed {
        warm.css.with(|stores| {
            time_phases(
                source,
                parse_only,
                stores,
                |folded, stores| tsv_css::__private::parse_folded_into(folded, stores),
                |stylesheet, folded, stores| {
                    let parsed = tsv_css::__private::parsed_ref(stylesheet, stores);
                    tsv_css::__private::format_folded_in(parsed, folded, doc_arena)
                },
            )
        })
    }
}

/// The formatted output's length, the output kept from the optimizer and dropped here — inside
/// the format timer, where `profile`'s `let _ =` drops it.
fn formatted_len(output: String) -> usize {
    std::hint::black_box(output).len()
}

/// A collection: a directory directly under the corpus root, and its share of the language's sums.
struct Collection {
    name: String,
    files: usize,
    bytes: usize,
    parse_us: f64,
    format_us: f64,
}

/// The collections `files` fall in, their sums at zero, and each file's index among them. A file
/// directly under `corpus` falls in `.`.
fn collections_of(corpus: &Path, files: &[PathBuf]) -> (Vec<Collection>, Vec<usize>) {
    let mut collections: Vec<Collection> = Vec::new();
    let mut indexes = Vec::with_capacity(files.len());
    for path in files {
        let mut parts = path.strip_prefix(corpus).unwrap_or(path).components();
        let name = match (parts.next(), parts.next()) {
            (Some(first), Some(_)) => first.as_os_str().to_string_lossy(),
            _ => ".".into(),
        };
        let index = collections
            .iter()
            .position(|collection| collection.name == name)
            .unwrap_or_else(|| {
                collections.push(Collection {
                    name: name.into_owned(),
                    files: 0,
                    bytes: 0,
                    parse_us: 0.0,
                    format_us: 0.0,
                });
                collections.len() - 1
            });
        indexes.push(index);
    }
    (collections, indexes)
}

/// The collections with a measured file, as a JSON array.
fn collections_json(collections: &[Collection]) -> String {
    let items: Vec<String> = collections
        .iter()
        .filter(|collection| collection.files > 0)
        .map(|c| {
            format!(
                "{{\"name\":{},\"files\":{},\"bytes\":{},\"parse_us\":{},\"format_us\":{}}}",
                json_string(&c.name),
                c.files,
                c.bytes,
                c.parse_us,
                c.format_us
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn json_string(text: &str) -> String {
    let escaped: Vec<String> = text
        .chars()
        .map(|c| match c {
            '"' | '\\' => format!("\\{c}"),
            c if c.is_control() => format!("\\u{:04x}", u32::from(c)),
            c => c.to_string(),
        })
        .collect();
    format!("\"{}\"", escaped.concat())
}

/// The median of `durations` in microseconds (the mean of the middle two for an even count;
/// zero for none) — `profile`'s per-file statistic.
fn median_us(durations: &mut [Duration]) -> f64 {
    durations.sort_unstable();
    let len = durations.len();
    if len == 0 {
        return 0.0;
    }
    let us = |d: Duration| d.as_secs_f64() * 1_000_000.0;
    if len % 2 == 1 {
        us(durations[len / 2])
    } else {
        f64::midpoint(us(durations[len / 2 - 1]), us(durations[len / 2]))
    }
}

/// `profile`'s directory walk: recurse, pruning the discovery safety nets, hidden directories
/// and the build-output heuristic; keep the extensions `tsv format` discovers.
fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if tsv_discover::is_safety_net(name)
                || name.starts_with('.')
                || tsv_discover::HEURISTIC_DIRS.contains(&name)
            {
                continue;
            }
            collect_files(&path, files);
        } else if tsv_discover::is_formattable(name) {
            files.push(path);
        }
    }
}
