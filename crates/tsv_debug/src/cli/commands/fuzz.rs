//! Dep-free seeded mutational fuzzer — the "coverage trifecta" fuzzing leg.
//!
//! ## Why this exists
//!
//! The fixture suite and the corpus gates only ever exercise **valid, real**
//! source. Three invariants must hold on *arbitrary* input too, and nothing else
//! guards them:
//!
//! 1. **No panic / hang-safety.** The parser must never crash on arbitrary bytes.
//!    Production WASM/CLI/FFI builds use `panic = "abort"`, so a panic there is a
//!    hard crash / DoS — and the corpus profile (`panic = "unwind"`) only ever
//!    catches panics on *real* code. This fuzzer drives mutated bytes through the
//!    parser+formatter under [`std::panic::catch_unwind`], so a panic is a
//!    reported finding, not a crash. A *hang* (the exponential-rebuild class)
//!    can't be caught in-process, so the loop leaves two tripwires instead:
//!    every attempt's input is written to a last-input repro file **before** the
//!    attempt (a killed hung run leaves its exact input on disk), and any attempt
//!    over `--slow-budget-ms` wall-clock is reported (never fatal — a new
//!    blowup instance shows up here first, on shapes `build_fanout_audit`'s
//!    synthetic axes don't build).
//! 2. **Idempotency.** For any input tsv accepts, `format` is a fixed point:
//!    `format(format(x)) == format(x)` (the fixture F1 invariant, here on inputs
//!    no fixture covers).
//! 3. **Structural reparse + leaf conservation.** `format(x)` must reparse to the
//!    *same document* (the [`roundtrip_audit`](super::roundtrip_audit) contract —
//!    output that mis-delimits but loses no characters is invisible to the
//!    char-frequency SAFETY check), reusing that command's structural-skeleton
//!    comparison, **plus** the complementary
//!    [`leaf_conservation_diff`](crate::audit::properties::leaf_conservation_diff)
//!    check — a still-parses value change (a mis-decoded string, a miscanonicalized
//!    number) the skeleton erases and so cannot see.
//!
//! Two more legs ride every attempt, each over the entry points the format leg never
//! reaches:
//!
//! - **The `locations` wire.** Every input the parser accepts is also written through
//!   the language's `convert_ast_json_bytes_with_locations` (the `{locations: true}` /
//!   `--locations` wire, whose line table the span-only audit wire never builds); a
//!   panic there is a finding.
//! - **The type strip.** Every TypeScript-family input goes through `tsv_ts::strip` at
//!   the unset-goal fallback the shipped entry points take: no panic, and on a strip,
//!   the strip's own contract (`strip_fixtures::contract_violations` — UTF-16 length and
//!   position identity, terminators kept) and its idempotence
//!   (`strip_fixtures::idempotence_failure`; a panic of its second strip is a
//!   `strip_panic`, like one of the first). Then the module goal a module loader strips
//!   at (`strip_fixtures::module_loader_violations`): the combined strip-and-imports walk
//!   returns what the strip and the import parse return apart, the unset goal agrees, the
//!   output strips again at the module goal to itself, and its loading import records are
//!   the source's — what lets a loader read a module's imports from its TypeScript and
//!   hand the engine the stripped JS. A refusal or a parse error is a verdict, not a
//!   finding, and a break of any of these is a `strip_contract`.
//! - **The import records.** Every TypeScript-family and Svelte input goes through
//!   `parse_imports` (TypeScript at the unset-goal fallback, as the strip) and the
//!   bindings' JSON writer in the language's wire coordinates: no panic, and on a parse,
//!   the records' own contract — sorted by start, each pair disjoint or nested (a dynamic
//!   import inside another's argument), every span in bounds and on character boundaries,
//!   a specifier or attributes span inside its record's, and every specifier decoding (the
//!   writer's `specifier_value`, which panics on one that does not).
//! - **The direct tape.** Every input the parser accepts is also written through its wire
//!   writer's tape copy (`tsv_ts::__private::write_tape`, at the goal the parse took;
//!   `tsv_css::__private::write_tape`; `tsv_svelte::__private::write_tape`) and graded against
//!   the same
//!   parse's span-only wire (`tsv_debug::tape::grade_direct_tape`: it prints back to the
//!   wire, and the transcoder canonicalizes the printback to the wire's tape) — a
//!   `tape_direct` finding when it does not.
//!
//! Each leg's graded count is floored: a run whose locations leg graded nothing, whose
//! strip leg stripped nothing (at either goal) although it had TypeScript seeds, whose imports leg
//! collected nothing although it had TypeScript or Svelte seeds, or whose tape leg wrote
//! nothing although it had seeds, fails rather than reporting a clean run it never made.
//!
//! **`--packages`** seeds the run from installed package trees: the walk enters
//! `node_modules`, `dist`, `build` and `target`, which every other corpus walk prunes, so a
//! `node_modules` path seeds every JS, TS, Svelte and CSS file its packages ship — the code a loader that strips
//! `.ts` inside `node_modules` faces, written by strangers (`npm run fuzz:packages`).
//!
//! **`--embedded css|ts`** reseeds the run from the `<style>` / `<script>` bodies of the
//! Svelte seeds (plus the standalone files of that language), so the CSS parser and
//! printer and the standalone TypeScript paths — strip included — get a seed set as
//! wide as the Svelte one; without it, `tests/fixtures` holds only a handful of
//! standalone `.css` and `.ts` inputs.
//!
//! ## Design
//!
//! Pure Rust, **zero new deps** (the tight-dep policy): a seeded SplitMix64 PRNG
//! and byte-level mutation operators over a seed corpus (`tests/fixtures` by
//! default). Seeded ⇒ deterministic ⇒ a cheap CI-able gate (`--seed S
//! --iterations N` reproduces exactly); unbounded iterations ⇒ discovery. Only
//! valid-UTF-8 mutants reach the parser (the `&str` boundary the real CLI/WASM
//! entry points enforce); a mutation that breaks UTF-8 is skipped, not counted.
//!
//! **Corpus-add-stable.** Each seed file draws its mutants from its **own** PRNG
//! stream, keyed by `(master seed, file path)` and scheduled round-robin — so
//! adding, removing, or renaming a fixture changes only *that file's* mutants:
//! every other file's stream is byte-identical, and a shrunken per-file budget
//! trims a stream's **tail** rather than rewriting it. A corpus edit therefore
//! can't reshuffle the gate onto an unrelated latent bug; it can only add the
//! new file's own mutants (which surfacing a real bug is the gate working).
//!
//! Beyond the corpus-derived gate run, two opt-in discovery aids: `--evolve`
//! feeds accepted mutants back into the seed pool (walking deeper into the
//! accepted-input space, where the formatter invariants actually bite), and
//! `--minimize` ddmin-shrinks each hard finding into a consumable reproduction.
//!
//! Not the differential leg (tsv-vs-canonical verdict): that needs the
//! sidecar. This stays pure-Rust and self-contained, matching the
//! `test262 --gate` / `roundtrip_audit --gate` direction.

use argh::FromArgs;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::format_source::{dump_extension, seed_reading};
use tsv_cli::cli::input::{ParserType, SourceReading};

use super::profile::{resolve_package_seed_files, resolve_seed_files};
use crate::audit::panic_hook::{CapturingPanicHook, take_last_panic};
use crate::audit::properties::{F1Outcome, f1_check};
use crate::audit::tally::CappedPaths;
use crate::audit::vacuity::check_graded_nonzero;
use crate::cli::CliError;
use crate::strip_fixtures::{contract_violations, idempotence_failure, module_loader_violations};

/// Seeded mutational fuzzer: mutate corpus bytes and assert the parser never
/// panics, `format` is idempotent, and formatted output reparses structurally
/// equal.
///
/// Defaults to `tests/fixtures` as the seed corpus. Deterministic for a given
/// `--seed` + corpus — and corpus-add-stable: each seed file's mutants come from
/// its own path-keyed PRNG stream, so a corpus edit changes only that file's
/// mutants. Raise `--iterations` (or vary `--seed`) for discovery; add
/// `--evolve` and `--minimize` there. Exits 1 on any finding (a panic, a
/// non-idempotent format, or output that doesn't reparse to the same document),
/// 0 when clean — so it doubles as a CI gate.
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "fuzz")]
#[expect(clippy::struct_excessive_bools)] // independent CLI flags
pub struct FuzzCommand {
    /// PRNG master seed (default 0) — same seed + corpus ⇒ identical run
    #[argh(option, default = "0")]
    seed: u64,

    /// number of mutated inputs to test (default 2000), scheduled round-robin
    /// over the seed files (each file's mutants come from its own stream)
    #[argh(option, default = "2000")]
    iterations: usize,

    /// max mutation operators applied per input (default 8)
    #[argh(option, default = "8")]
    max_mutations: usize,

    /// cap the number of seed-corpus files loaded (0 = unlimited)
    #[argh(option, default = "0")]
    limit: usize,

    /// stop after this many HARD findings (0 = run all iterations; default 20).
    /// Soft findings (structural_divergence) never stop the run — they're only
    /// counted (they need canonical confirmation and are render-model noisy over
    /// Svelte; see below).
    #[argh(option, default = "20")]
    max_findings: usize,

    /// also fail (exit 1) on soft `structural_divergence` findings. Off by
    /// default: like `roundtrip_audit --gate`, the divergent bucket is render-
    /// model noise over Svelte and needs canonical confirmation
    /// (`roundtrip_audit --canonical-all`) to be trusted — so it's reported but
    /// non-fatal unless you're in discovery mode
    #[argh(switch)]
    strict: bool,

    /// wall-clock budget per attempt in ms (default 2000); attempts over it are
    /// reported, never fatal — the tripwire for a NEW exponential-rebuild
    /// instance on shapes `build_fanout_audit`'s synthetic axes don't build
    #[argh(option, default = "2000")]
    slow_budget_ms: u64,

    /// discovery mode: a mutant that passes every invariant joins the seed pool
    /// (bounded at 2x the initial corpus), so later mutants walk deeper into the
    /// ACCEPTED-input space — the formatter's coverage. Off by default: the
    /// gate's mutant set should stay corpus-derived and prefix-stable
    #[argh(switch)]
    evolve: bool,

    /// ddmin-shrink each stored HARD finding before reporting/dumping: greedily
    /// remove byte chunks while the same outcome reproduces (bounded probes).
    /// Without it a finding is a whole seed file with up to --max-mutations
    /// random edits
    #[argh(switch)]
    minimize: bool,

    /// write each failing input to this directory for reproduction
    #[argh(option)]
    dump_dir: Option<String>,

    /// disable Svelte-5 render-time whitespace normalization before the
    /// structural compare (default: on, matching `roundtrip_audit`)
    #[argh(switch)]
    no_render: bool,

    /// emit JSON
    #[argh(switch)]
    json: bool,

    /// seed from the `<style>` (`css`) or `<script>` (`ts`) bodies of the Svelte
    /// seeds, plus the standalone files of that language, in place of the corpus as
    /// found — the wide CSS and standalone-TypeScript seed sets
    #[argh(option)]
    embedded: Option<EmbeddedSeeds>,

    /// seed from installed package trees: the walk enters `node_modules`, `dist`, `build`
    /// and `target`, which it otherwise prunes, so the paths (required) can name a
    /// `node_modules` and seed every JS, TS, Svelte and CSS file its packages ship
    #[argh(switch)]
    packages: bool,

    /// seed corpus file paths / directories (default: tests/fixtures)
    #[argh(positional)]
    paths: Vec<String>,
}

/// The language `--embedded` reseeds the run with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EmbeddedSeeds {
    /// `<style>` bodies + standalone `.css` files.
    Css,
    /// `<script>` bodies (instance and module) + standalone TypeScript-family files.
    Ts,
}

impl std::str::FromStr for EmbeddedSeeds {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "css" => Ok(Self::Css),
            "ts" => Ok(Self::Ts),
            other => Err(format!("unknown --embedded language {other:?} (css or ts)")),
        }
    }
}

impl EmbeddedSeeds {
    fn parser(self) -> ParserType {
        match self {
            Self::Css => ParserType::Css,
            Self::Ts => ParserType::TypeScript,
        }
    }
}

/// The embedded bodies of one Svelte seed in `lang`, as `(display suffix, text)`: the
/// `<style>` content, or the instance and module `<script>` contents. A seed tsv cannot
/// parse yields nothing (its regions are not known), as does an empty body.
fn embedded_bodies(src: &str, lang: EmbeddedSeeds) -> Vec<(&'static str, String)> {
    let Ok(root) = tsv_svelte::__private::parse(src) else {
        return Vec::new();
    };
    let mut bodies = Vec::new();
    let mut push = |suffix: &'static str, span: tsv_lang::Span| {
        let text = &src[span.range()];
        if !text.trim().is_empty() {
            bodies.push((suffix, text.to_string()));
        }
    };
    match lang {
        EmbeddedSeeds::Css => {
            if let Some(style) = &root.css {
                push("#style", style.content_span);
            }
        }
        EmbeddedSeeds::Ts => {
            if let Some(script) = &root.instance {
                push("#script", script.content.span);
            }
            if let Some(script) = &root.module {
                push("#module", script.content.span);
            }
        }
    }
    bodies
}

/// A dep-free SplitMix64 PRNG — deterministic, tiny, no external crate.
///
/// `pub(crate)` because `compile_fuzz` seeds its mutants from the same generator:
/// two independent "the" SplitMix64s would be a silent drift hazard, and the
/// corpus-add-stability property below is stated once here for both fuzzers.
pub(crate) struct Rng {
    state: u64,
}

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A value in `[0, n)`; 0 when `n == 0`.
    pub(crate) fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    fn byte(&mut self) -> u8 {
        (self.next_u64() & 0xff) as u8
    }
}

/// Per-file stream seed: FNV-1a over the path bytes XOR the master seed,
/// finalized through one SplitMix64 step. Keying each file's mutant stream by
/// its own path is what makes the gate corpus-add-stable (see the module doc).
pub(crate) fn stream_seed(master: u64, path: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325; // FNV-1a offset basis
    for &b in path.as_bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3); // FNV-1a prime
    }
    Rng::new(h ^ master).next_u64()
}

/// Bytes that push a mutant toward *structurally* interesting input — the
/// delimiters, operators, and whitespace where parser/formatter edge cases live —
/// rather than uniformly-random noise that almost always fails to parse.
const INTERESTING: &[u8] = b"{}()[]<>;:,.\"'`/\\=+-*&|!?@#$%^~\n\t abc012";

/// Multi-byte sequences the single-byte ops essentially never assemble: the
/// unicode span/width stress set (NBSP, zero-width space, BOM, a combining
/// mark, CJK, a 4-byte emoji) plus CR/CRLF. Without these the fuzzer is blind
/// to non-ASCII span math — bit-flips almost never form valid multi-byte UTF-8,
/// so those mutants die at the `from_utf8` boundary.
const INTERESTING_SEQUENCES: &[&str] = &[
    "\u{A0}",
    "\u{200B}",
    "\u{FEFF}",
    "e\u{301}",
    "\u{4E2D}",
    "\u{1F600}",
    "\r\n",
    "\r",
];

/// Structure-bearing tokens byte-level ops essentially never assemble — Svelte
/// block/tag delimiters, TS operators, comment fences, CSS forms — aimed at the
/// parser's ACCEPT paths: a mutant must parse before the F1/reparse invariants
/// grade the formatter at all.
const INTERESTING_TOKENS: &[&str] = &[
    "{#if ",
    "{:else}",
    "{/if}",
    "{#each ",
    "{/each}",
    "{#snippet ",
    "{/snippet}",
    "{@render ",
    "{@const ",
    "{@html ",
    "${",
    "/**",
    "*/",
    "//",
    "<!--",
    "-->",
    // the format-ignore directive on its own line: a freeze composes with whatever the
    // byte-level ops land beside it (a comment, a paren shell), which is the pairing no
    // injection audit makes on its own — each injects one thing
    "// prettier-ignore\n",
    "</script>",
    "<script>",
    "=>",
    "?.",
    "...",
    " satisfies ",
    " as const",
    " extends ",
    "@media ",
    "calc(",
    "url(",
    "!important",
    "\\3A ",
];

/// Insert one of `set` at a random position, snapped forward to a UTF-8
/// boundary so a splice into the middle of an existing multi-byte char doesn't
/// waste the mutant on invalid UTF-8.
fn insert_str(rng: &mut Rng, buf: &mut Vec<u8>, set: &[&str]) {
    let s = set[rng.below(set.len())];
    let mut at = rng.below(buf.len() + 1);
    while at < buf.len() && (buf[at] & 0xC0) == 0x80 {
        at += 1;
    }
    for (k, b) in s.bytes().enumerate() {
        buf.insert(at + k, b);
    }
}

/// Apply 1..=`max_ops` byte-level mutation operators to a copy of `seed`.
fn mutate(rng: &mut Rng, seed: &[u8], max_ops: usize) -> Vec<u8> {
    let mut buf = seed.to_vec();
    let ops = 1 + rng.below(max_ops.max(1));
    for _ in 0..ops {
        if buf.is_empty() {
            buf.push(rng.byte());
            continue;
        }
        match rng.below(10) {
            // Flip one bit.
            0 => {
                let i = rng.below(buf.len());
                buf[i] ^= 1u8 << rng.below(8);
            }
            // Overwrite a byte with an interesting one.
            1 => {
                let i = rng.below(buf.len());
                buf[i] = INTERESTING[rng.below(INTERESTING.len())];
            }
            // Overwrite a byte with a random one.
            2 => {
                let i = rng.below(buf.len());
                buf[i] = rng.byte();
            }
            // Insert an interesting byte.
            3 => {
                let i = rng.below(buf.len() + 1);
                buf.insert(i, INTERESTING[rng.below(INTERESTING.len())]);
            }
            // Delete a byte.
            4 => {
                let i = rng.below(buf.len());
                buf.remove(i);
            }
            // Duplicate a short chunk elsewhere (grows nesting / repetition).
            5 => {
                let len = buf.len();
                let start = rng.below(len);
                let chunk_len = 1 + rng.below((len - start).min(16));
                let chunk = buf[start..start + chunk_len].to_vec();
                let at = rng.below(buf.len() + 1);
                for (k, b) in chunk.into_iter().enumerate() {
                    buf.insert(at + k, b);
                }
            }
            // Truncate (keep at least one byte).
            6 => {
                let i = rng.below(buf.len());
                buf.truncate(i.max(1));
            }
            // Insert a multi-byte unicode/CRLF sequence (span/width stress).
            7 => insert_str(rng, &mut buf, INTERESTING_SEQUENCES),
            // Insert a structure-bearing token (aimed at the accept paths).
            8 => insert_str(rng, &mut buf, INTERESTING_TOKENS),
            // Swap two bytes.
            _ => {
                let a = rng.below(buf.len());
                let b = rng.below(buf.len());
                buf.swap(a, b);
            }
        }
    }
    buf
}

/// What one guarded attempt on a mutated input produced: a panic, or the shared
/// [`F1Outcome`] of the invariant checks (whose `Rejected` / `Ok` aren't findings).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// A leg panicked (the DoS-safety violation): the parse + format leg, the
    /// `locations` wire, the type strip, or the import records.
    Panic(Leg),
    /// The type strip produced output that breaks its own contract or its idempotence
    /// (the finding's detail names which).
    StripContract,
    /// The import records break their own contract (the finding's detail names which).
    ImportsContract,
    /// A wire writer's direct tape is not its JSON wire (the finding's detail says how).
    TapeDirect,
    /// The shared F1 checks ([`f1_check`]) ran to a verdict.
    Checked(F1Outcome),
}

/// Which leg of an attempt was running — what a caught panic is attributed to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Leg {
    /// Parse, format, reparse, format again ([`f1_check`]).
    Format,
    /// The `locations` wire of the accepted input.
    Locations,
    /// `tsv_ts::strip` on a TypeScript-family input.
    Strip,
    /// `parse_imports` and its JSON writer on a TypeScript-family or Svelte input.
    Imports,
    /// A wire writer's tape copy on an accepted input.
    Tape,
}

impl Outcome {
    /// A **reliable, dep-free** finding — always a real bug, so it fails the run
    /// (exit 1): a panic breaks DoS-safety, and the rest is [`F1Outcome::is_hard`].
    /// `structural_divergence` is deliberately excluded — it's the soft,
    /// canonical-confirmation-needing bucket (see [`FuzzCommand::strict`]).
    fn is_hard(self) -> bool {
        match self {
            Self::Panic(_) | Self::StripContract | Self::ImportsContract | Self::TapeDirect => true,
            Self::Checked(outcome) => outcome.is_hard(),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Panic(Leg::Format) => "panic",
            Self::Panic(Leg::Locations) => "locations_panic",
            Self::Panic(Leg::Strip) => "strip_panic",
            Self::StripContract => "strip_contract",
            Self::Panic(Leg::Imports) => "imports_panic",
            Self::ImportsContract => "imports_contract",
            Self::Panic(Leg::Tape) => "tape_panic",
            Self::TapeDirect => "tape_direct",
            Self::Checked(outcome) => outcome.label(),
        }
    }
}

/// What one guarded attempt produced: its [`Outcome`], the finding's detail (a strip or
/// imports contract break), and which of the extra legs graded the input — the counts
/// their vacuity floors read.
struct Attempt {
    outcome: Outcome,
    detail: Option<String>,
    /// The `locations` wire was written (the input parsed).
    locations: bool,
    /// The goals the type strip produced output at (not a refusal or a parse error).
    stripped: Stripped,
    /// The import records were collected (the input parsed).
    imports: bool,
    /// A direct tape was written and graded (the input parsed).
    taped: bool,
}

/// One guarded attempt: write the last-input repro, clear the panic slot, run every leg
/// under one `catch_unwind` — the shared [`f1_check`], then the `locations` wire of an
/// accepted input, then the type strip of a TypeScript-family input, then the import
/// records of a TypeScript-family or Svelte input — and map a panic to
/// [`Outcome::Panic`] of the leg that was running.
///
/// A hard format verdict ends the attempt (it is the finding); a soft or clean one
/// lets the other legs grade the same input, and a strip or imports contract break
/// outranks it.
fn attempt(src: &str, reading: SourceReading, render: bool, last: &mut LastInput) -> Attempt {
    last.write(reading, src);
    let _ = take_last_panic();
    let mut leg = Leg::Format;
    let mut locations = false;
    let mut stripped = Stripped::default();
    let mut imports = false;
    let mut taped = false;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let f1 = f1_check(src, reading, render);
        if f1.is_hard() {
            return (Outcome::Checked(f1), None);
        }
        if f1 != F1Outcome::Rejected {
            leg = Leg::Locations;
            locations = locations_wire(src, reading);
        }
        if reading.parser == ParserType::TypeScript {
            leg = Leg::Strip;
            let (did_strip, finding) = strip_check(src);
            stripped = did_strip;
            if let Some((outcome, detail)) = finding {
                return (outcome, Some(detail));
            }
        }
        if reading.parser != ParserType::Css {
            leg = Leg::Imports;
            let (collected, broken) = imports_check(src, reading);
            imports = collected;
            if let Some(detail) = broken {
                return (Outcome::ImportsContract, Some(detail));
            }
        }
        if f1 != F1Outcome::Rejected {
            leg = Leg::Tape;
            let (graded, broken) = tape_check(src, reading);
            taped = graded;
            if let Some(detail) = broken {
                return (Outcome::TapeDirect, Some(detail));
            }
        }
        (Outcome::Checked(f1), None)
    }));
    let (outcome, detail) = result.unwrap_or((Outcome::Panic(leg), None));
    Attempt {
        outcome,
        detail,
        locations,
        stripped,
        imports,
        taped,
    }
}

/// Write `src`'s direct tape (its wire writer's tape copy — TypeScript at the goal the
/// unset-goal fallback takes, as the strip; CSS; Svelte) and grade it against the same parse's
/// span-only wire. Returns whether it was written (the input parsed), and why it failed.
fn tape_check(src: &str, reading: SourceReading) -> (bool, Option<String>) {
    let mut transcoder = crate::transcoder::Transcoder::new();
    let mut sink = tsv_lang::tape::TapeSink::new();
    let graded = match reading.parser {
        ParserType::TypeScript => {
            let Ok(ast) = tsv_ts::__private::parse_or_fallback(src, reading.reading) else {
                return (false, None);
            };
            let json = tsv_ts::__private::convert_ast_json_bytes(&ast, src);
            tsv_ts::__private::write_tape(&ast, src, &mut sink);
            crate::tape::grade_direct_tape(
                &mut sink,
                crate::tape::wire_source("typescript", src),
                &json,
                &mut transcoder,
            )
        }
        ParserType::Css => {
            let Ok(ast) = tsv_css::__private::parse(src) else {
                return (false, None);
            };
            let json = tsv_css::__private::convert_ast_json_bytes(&ast, src);
            crate::tape::grade_css_direct_tape(src, &json, &mut transcoder, &mut sink)
        }
        ParserType::Svelte => {
            let Ok(ast) = tsv_svelte::__private::parse(src) else {
                return (false, None);
            };
            let json = tsv_svelte::__private::convert_ast_json_bytes(&ast, src);
            crate::tape::grade_svelte_direct_tape(src, &json, &mut transcoder, &mut sink)
        }
    };
    (true, graded.err())
}

/// Write the `locations` wire of `src` — the `{locations: true}` / `--locations`
/// product, with its line table — parsed the way [`f1_check`] parses it. Returns
/// whether the input parsed (the leg graded it); the bytes are discarded, since the
/// leg's property is that writing them does not panic (`npm run check:loc` grades
/// their content over the fixtures).
fn locations_wire(src: &str, reading: SourceReading) -> bool {
    let wire = match reading.parser {
        ParserType::TypeScript => tsv_ts::__private::parse_or_fallback(src, reading.reading)
            .ok()
            .map(|ast| tsv_ts::__private::convert_ast_json_bytes_with_locations(&ast, src)),
        ParserType::Svelte => tsv_svelte::__private::parse(src)
            .ok()
            .map(|ast| tsv_svelte::__private::convert_ast_json_bytes_with_locations(&ast, src)),
        ParserType::Css => tsv_css::__private::parse(src)
            .ok()
            .map(|ast| tsv_css::__private::convert_ast_json_bytes_with_locations(&ast, src)),
    };
    wire.is_some_and(|bytes| !bytes.is_empty())
}

/// Strip `src` at the unset-goal fallback (`tsv_ts::strip`, what `tsv strip <file.ts>`
/// and a bare `strip_typescript(source)` run) and check the output the way the strip
/// corpus differential does (`strip --stdin`'s reply): the position contract and
/// idempotence. Then grade the module goal a module loader strips at
/// (`strip_fixtures::module_loader_violations`): one verdict from the combined
/// strip-and-imports walk and the two apart, the unset goal agreeing, the output still a
/// module, and its loading import records the source's. The strip reads TypeScript alone, so a
/// JS seed is stripped as TypeScript too, as a caller handing it over would have it. Returns
/// whether each goal stripped, and the finding with its detail: [`Outcome::StripContract`]
/// carrying the joined breaks, or [`Outcome::Panic`] of [`Leg::Strip`] when the second strip of
/// the unset-goal idempotence check panicked (caught there, its location recorded by the
/// capturing hook).
fn strip_check(src: &str) -> (Stripped, Option<(Outcome, String)>) {
    let unset = tsv_ts::strip(src).ok().map(|stripped| stripped.code);
    let mut broken: Vec<String> = Vec::new();
    let mut outcome = Outcome::StripContract;
    if let Some(code) = unset.as_deref() {
        broken.extend(
            contract_violations(src, code)
                .into_iter()
                .map(|(check, detail)| format!("{}: {detail}", check.as_str())),
        );
        if let Some(failure) = idempotence_failure(src, code, None) {
            if failure.is_panic() {
                outcome = Outcome::Panic(Leg::Strip);
                broken.insert(0, failure.to_string());
            } else {
                broken.push(failure.to_string());
            }
        }
    }
    let (module, module_broken) = module_loader_violations(src, unset.as_deref());
    broken.extend(
        module_broken
            .into_iter()
            .map(|detail| format!("module goal: {detail}")),
    );
    (
        Stripped {
            unset: unset.is_some(),
            module,
        },
        (!broken.is_empty()).then(|| (outcome, broken.join("; "))),
    )
}

/// Which goals the strip leg's strips produced output at.
#[derive(Clone, Copy, Default)]
struct Stripped {
    /// The unset-goal fallback.
    unset: bool,
    /// The module goal.
    module: bool,
}

/// Collect the import records of `src` (`parse_imports`; TypeScript in the seed's dialect at the
/// unset-goal fallback, what a bare `parse_imports_typescript(source)` runs), write them as the
/// bindings do (`write_imports_json`, in the language's wire coordinates), and check
/// their contract. Returns whether they were collected, and the joined breaks.
fn imports_check(src: &str, reading: SourceReading) -> (bool, Option<String>) {
    let (imports, coordinates) = match reading.parser {
        ParserType::TypeScript => (
            tsv_ts::__private::parse_imports_into(
                src,
                reading.reading,
                &mut tsv_ts::ast::AstStores::new(),
            )
            .ok(),
            tsv_ts::WIRE_COORDINATES,
        ),
        ParserType::Svelte => (
            tsv_svelte::parse_imports(src).ok(),
            tsv_svelte::WIRE_COORDINATES,
        ),
        ParserType::Css => return (false, None),
    };
    let Some(imports) = imports else {
        return (false, None);
    };
    let broken = import_record_violations(src, &imports.records);
    if !broken.is_empty() {
        // a violation the writer would panic on (a span out of bounds) reports here, with
        // its detail, rather than as a bare panic out of the writer
        return (true, Some(broken.join("; ")));
    }
    // the bindings' writer must not panic on any collected records — it decodes every
    // specifier (`specifier_value`, which panics on one that does not decode); their bytes
    // are graded by `tests/imports_fixtures_tests.rs`, not here
    let _ = tsv_ts::__private::write_imports_json(&imports, src, coordinates);
    (true, None)
}

/// Every way `records`, collected from `src`, break the records' contract: sorted by
/// start, each pair disjoint or one nested in the other (a dynamic import in another's
/// argument), every span in bounds and on character boundaries, a specifier or
/// attributes span inside its record's. A specifier that does not decode is the writer's
/// panic (`specifier_value`), not a violation here.
fn import_record_violations(src: &str, records: &[tsv_ts::ImportRecord]) -> Vec<String> {
    let in_bounds = |span: tsv_ts::Span| {
        span.start <= span.end
            && src.is_char_boundary(span.start as usize)
            && src.is_char_boundary(span.end as usize)
    };
    let inside = |inner: tsv_ts::Span, outer: tsv_ts::Span| {
        outer.start <= inner.start && inner.end <= outer.end
    };
    let mut broken = Vec::new();
    // the ends of the records still open at the current start, innermost last
    let mut open: Vec<u32> = Vec::new();
    let mut prev_start = None;
    for (i, record) in records.iter().enumerate() {
        let span = record.span;
        if !in_bounds(span) {
            broken.push(format!("record {i}: span {span:?} out of bounds"));
            continue;
        }
        if prev_start.is_some_and(|prev| span.start < prev) {
            broken.push(format!("record {i}: starts before the record ahead of it"));
        }
        prev_start = Some(span.start);
        while open.last().is_some_and(|&end| end <= span.start) {
            open.pop();
        }
        if open.last().is_some_and(|&end| span.end > end) {
            broken.push(format!(
                "record {i}: span {span:?} overlaps a record it is not nested in"
            ));
        }
        open.push(span.end);
        if let Some(specifier) = record.specifier
            && (!in_bounds(specifier) || !inside(specifier, span))
        {
            broken.push(format!(
                "record {i}: specifier {specifier:?} outside its record {span:?}"
            ));
        }
        if let Some(attributes) = record.attributes
            && (!in_bounds(attributes) || !inside(attributes, span))
        {
            broken.push(format!(
                "record {i}: attributes {attributes:?} outside its record {span:?}"
            ));
        }
    }
    broken
}

/// Best-effort pre-attempt repro file: written **before** every parse/format
/// attempt and removed on an orderly exit, so an input that HANGS the formatter
/// (the exponential-rebuild class — `catch_unwind` can't see an infinite loop)
/// leaves its exact bytes on disk for triage after the process is killed.
struct LastInput {
    /// The paths written this run (one per extension), removed on cleanup.
    paths: HashSet<PathBuf>,
    warned: bool,
}

impl LastInput {
    fn new() -> Self {
        Self {
            paths: HashSet::new(),
            warned: false,
        }
    }

    /// The per-process repro path pattern, for the startup notice.
    fn pattern() -> PathBuf {
        std::env::temp_dir().join(format!("tsv_fuzz_last_input_{}.*", std::process::id()))
    }

    fn write(&mut self, reading: SourceReading, src: &str) {
        let path = std::env::temp_dir().join(format!(
            "tsv_fuzz_last_input_{}.{}",
            std::process::id(),
            dump_extension(reading)
        ));
        match std::fs::write(&path, src) {
            Ok(()) => {
                self.paths.insert(path);
            }
            Err(e) => {
                if !self.warned {
                    eprintln!(
                        "warning: cannot write last-input repro {}: {e}",
                        path.display()
                    );
                    self.warned = true;
                }
            }
        }
    }

    fn cleanup(self) {
        for p in self.paths {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// One recorded finding, enough to reproduce and triage.
struct Finding {
    /// The mutation iteration that produced it, or `None` when the *unmutated*
    /// seed file itself violated an invariant (the pristine pass).
    iteration: Option<usize>,
    reading: SourceReading,
    outcome: Outcome,
    seed_path: String,
    input: String,
    /// The panic's text and location, or a strip contract break's detail.
    detail: Option<String>,
}

/// A loaded seed-corpus entry.
struct Seed {
    display: String,
    bytes: Vec<u8>,
    reading: SourceReading,
    /// This file's own mutant stream — keyed by `(master seed, path)`, so a
    /// corpus edit elsewhere never changes the mutants THIS file produces.
    rng: Rng,
}

/// Bound on stored findings per severity (they hold the mutant text, so a noisy
/// discovery run must not balloon memory — the counts stay exact regardless).
/// Hard findings get their **own** store so a noisy soft
/// (`structural_divergence`) run can never crowd a hard finding's reproduction
/// out of the report/dump.
const HARD_STORE_CAP: usize = 100;
const SOFT_STORE_CAP: usize = 50;

/// The findings a run accumulates: exact counts plus bounded per-severity
/// stores of the findings themselves.
///
/// Owns the counters so both passes (pristine seeds, then mutants) share one
/// [`Self::record`] rather than threading a `&mut` per counter through a closure.
struct Found {
    hard: usize,
    soft: usize,
    hard_store: Vec<Finding>,
    soft_store: Vec<Finding>,
}

impl Found {
    fn new() -> Self {
        Self {
            hard: 0,
            soft: 0,
            hard_store: Vec::new(),
            soft_store: Vec::new(),
        }
    }

    /// Count a finding and store it if its severity's store has room.
    /// `iteration` is `None` for a pristine (unmutated) seed.
    fn record(
        &mut self,
        outcome: Outcome,
        detail: Option<String>,
        iteration: Option<usize>,
        seed_path: &str,
        reading: SourceReading,
        src: &str,
    ) {
        let (count, store, cap) = if outcome.is_hard() {
            (&mut self.hard, &mut self.hard_store, HARD_STORE_CAP)
        } else {
            (&mut self.soft, &mut self.soft_store, SOFT_STORE_CAP)
        };
        *count += 1;
        if store.len() < cap {
            // A leg's panic is caught by `attempt` and its record taken here; the second
            // strip's is caught (and its record taken) inside the strip leg, which hands
            // it over as the detail
            let detail = if matches!(outcome, Outcome::Panic(_)) {
                detail.or_else(take_last_panic)
            } else {
                detail
            };
            store.push(Finding {
                iteration,
                reading,
                outcome,
                seed_path: seed_path.to_string(),
                input: src.to_string(),
                detail,
            });
        }
    }
}

/// Probe budget per finding for `--minimize` — each probe is a full
/// parse+format attempt on a shrinking input (cheap; panicky findings pay
/// unwind cost per probe).
const MINIMIZE_PROBE_BUDGET: usize = 1000;

/// Greedy ddmin-lite: repeatedly remove byte chunks (halving the chunk size on
/// stall) while the SAME outcome reproduces. Deterministic and bounded by
/// [`MINIMIZE_PROBE_BUDGET`]. The result is a locally minimal reproduction —
/// the point is a consumable finding, not a global minimum.
fn minimize(
    orig: &str,
    reading: SourceReading,
    render: bool,
    target: Outcome,
    last: &mut LastInput,
) -> String {
    let mut best = orig.as_bytes().to_vec();
    let mut probes = 0usize;
    let mut chunk = (best.len() / 2).max(1);
    loop {
        let mut removed_any = false;
        let mut i = 0;
        while i < best.len() && probes < MINIMIZE_PROBE_BUDGET {
            let end = (i + chunk).min(best.len());
            let mut cand = Vec::with_capacity(best.len() - (end - i));
            cand.extend_from_slice(&best[..i]);
            cand.extend_from_slice(&best[end..]);
            probes += 1;
            let reproduces = !cand.is_empty()
                && std::str::from_utf8(&cand)
                    .is_ok_and(|s| attempt(s, reading, render, last).outcome == target);
            if reproduces {
                best = cand;
                removed_any = true; // retry the same offset at this chunk size
            } else {
                i += chunk;
            }
        }
        if probes >= MINIMIZE_PROBE_BUDGET || (chunk == 1 && !removed_any) {
            break;
        }
        if !removed_any {
            chunk = (chunk / 2).max(1);
        }
    }
    // `best` is valid UTF-8 by construction (candidates are only accepted after
    // a successful `from_utf8`); the fallback is pure defensiveness.
    String::from_utf8(best).unwrap_or_else(|_| orig.to_string())
}

/// Cap on stored slow-attempt entries (the count stays exact).
const SLOW_STORE_CAP: usize = 20;

/// Wall-clock outliers: attempts that exceeded `--slow-budget-ms`. Never fatal —
/// debug-build timing is noisy — but a NEW exponential-rebuild instance shows
/// up here first.
struct Slow {
    count: usize,
    store: Vec<(String, u128)>,
}

impl Slow {
    fn new() -> Self {
        Self {
            count: 0,
            store: Vec::new(),
        }
    }

    fn track(&mut self, elapsed: Duration, budget_ms: u64, origin: impl FnOnce() -> String) {
        if elapsed.as_millis() > u128::from(budget_ms) {
            self.count += 1;
            if self.store.len() < SLOW_STORE_CAP {
                self.store.push((origin(), elapsed.as_millis()));
            }
        }
    }
}

/// How many inputs each extra leg graded — what the legs' vacuity floors read.
#[derive(Default)]
struct LegCounts {
    /// Inputs written through the `locations` wire.
    locations: usize,
    /// Inputs the type strip stripped (a refusal or a parse error grades no output).
    stripped: usize,
    /// Inputs the type strip stripped at the module goal.
    stripped_module: usize,
    /// Inputs whose import records were collected (a parse error grades none).
    imports: usize,
    /// Inputs whose direct tape was written and graded.
    taped: usize,
}

impl LegCounts {
    /// Count one attempt's legs, passing the attempt through.
    fn count(&mut self, attempt: Attempt) -> Attempt {
        self.locations += usize::from(attempt.locations);
        self.stripped += usize::from(attempt.stripped.unset);
        self.stripped_module += usize::from(attempt.stripped.module);
        self.imports += usize::from(attempt.imports);
        self.taped += usize::from(attempt.taped);
        attempt
    }
}

impl FuzzCommand {
    /// One seed entry, with its own path-keyed stream.
    fn seed_entry(&self, display: String, bytes: Vec<u8>, reading: SourceReading) -> Seed {
        Seed {
            reading,
            rng: Rng::new(stream_seed(self.seed, &display)),
            display,
            bytes,
        }
    }

    pub(crate) fn run(self) -> Result<(), CliError> {
        // Intentionally-invalid fixtures are poor seeds (they don't parse), but
        // they're still valid *bytes* to mutate — keep them, so no subject filter;
        // the shared resolution caps the count and fails loud on an empty walk.
        let files = if self.packages {
            resolve_package_seed_files(&self.paths, self.limit)?
        } else {
            resolve_seed_files(&self.paths, self.limit)?
        };

        let mut skipped_unreadable = 0usize;
        let mut seeds: Vec<Seed> = Vec::new();
        for p in &files {
            let display = p.to_string_lossy().into_owned();
            let Ok(bytes) = std::fs::read(p) else {
                skipped_unreadable += 1;
                continue;
            };
            let reading = seed_reading(p);
            match self.embedded {
                None => seeds.push(self.seed_entry(display, bytes, reading)),
                // The standalone files of the language stay seeds as they are
                Some(lang) if reading.parser == lang.parser() => {
                    seeds.push(self.seed_entry(display, bytes, reading));
                }
                // A Svelte seed gives its bodies in the language, each its own seed
                // (and stream, keyed by the suffixed display name)
                Some(lang) if reading.parser == ParserType::Svelte => {
                    let Ok(src) = std::str::from_utf8(&bytes) else {
                        continue;
                    };
                    for (suffix, body) in embedded_bodies(src, lang) {
                        seeds.push(self.seed_entry(
                            format!("{display}{suffix}"),
                            body.into_bytes(),
                            lang.parser().into(),
                        ));
                    }
                }
                Some(_) => {}
            }
        }
        seeds.retain(|s| !s.bytes.is_empty());

        // Resolution already rejects an empty walk; this is the narrower question
        // below it — every resolved file was unreadable or empty of bytes (or, under
        // `--embedded`, held no body in the language).
        check_graded_nonzero(seeds.len(), "readable non-empty seed files")?;
        let has_ts_seeds = seeds
            .iter()
            .any(|s| s.reading.parser == ParserType::TypeScript);
        let has_imports_seeds = seeds.iter().any(|s| s.reading.parser != ParserType::Css);

        if let Some(dir) = &self.dump_dir
            && let Err(e) = std::fs::create_dir_all(dir)
        {
            eprintln!("Error: cannot create dump dir {dir}: {e}");
            return Err(CliError::Failed);
        }

        let render = !self.no_render;
        let mut last_input = LastInput::new();
        eprintln!(
            "last-input repro: {} (written before each attempt; removed on a clean exit — \
             if this run hangs, the hung input is in that file)",
            LastInput::pattern().display()
        );

        // Record each panic's message/location instead of letting the default
        // hook print it (the fuzzer triggers panics on purpose).
        let hook = CapturingPanicHook::install();

        let mut tested = 0usize;
        let mut skipped_non_utf8 = 0usize;
        let mut rejected = 0usize;
        let mut ok = 0usize;
        let mut evolved = 0usize;
        // The pristine seeds that reflowed (see the pass-1 soft arm): an exact count and a
        // bounded path sample.
        let mut reflow_paths = CappedPaths::default();
        let mut found = Found::new();
        let mut slow = Slow::new();
        let mut legs = LegCounts::default();

        // Pass 1 — every seed **as authored**. The mutation loop below only ever drives
        // mutants, so a pristine corpus file is never itself checked; yet the corpus is
        // the richest source of real, formatter-reachable inputs. Over `tests/fixtures`
        // this is the only gate that drives the *non-`input.*`* fixture files — the
        // validator claims F1 on `input.*` alone, so `output_prettier.*`, `variant_*`
        // and `unformatted_*` (all real, formatter-reachable code) went unchecked.
        for seed in &seeds {
            let Ok(src) = std::str::from_utf8(&seed.bytes) else {
                skipped_non_utf8 += 1;
                continue;
            };
            tested += 1;

            let started = Instant::now();
            let Attempt {
                outcome, detail, ..
            } = legs.count(attempt(src, seed.reading, render, &mut last_input));
            slow.track(started.elapsed(), self.slow_budget_ms, || {
                format!("as authored · {}", seed.display)
            });

            match outcome {
                Outcome::Checked(F1Outcome::Rejected) => rejected += 1,
                Outcome::Checked(F1Outcome::Ok) => ok += 1,
                // The soft (structural_divergence) verdict does not FAIL a pristine
                // seed: over `tests/fixtures` the corpus deliberately holds
                // mis-formatted files (`unformatted_*`) whose formatting legitimately
                // reflows the whitespace skeleton, and structural reparse is
                // `roundtrip_audit`'s gate anyway (it has the canonical confirmation
                // this compare lacks). It is still REPORTED: over a real-code corpus
                // (`npm run idempotency:sweep`) there are no `unformatted_*` files,
                // so every one of these wants triage — and a count with no paths is
                // not actionable. The seed path IS the reproduction (an unmutated file
                // on disk), so record that rather than dumping the input.
                f if !f.is_hard() => reflow_paths.push(seed.display.clone()),
                finding => found.record(finding, detail, None, &seed.display, seed.reading, src),
            }
        }

        // Pass 2 — mutants, round-robin over the (sorted) seed files, each file
        // drawing from its own stream (the corpus-add-stability property).
        let evolve_cap = seeds.len() * 2;
        for iteration in 0..self.iterations {
            let idx = iteration % seeds.len();
            let mutated = {
                let Seed { rng, bytes, .. } = &mut seeds[idx];
                mutate(rng, bytes, self.max_mutations)
            };
            let Ok(src) = std::str::from_utf8(&mutated) else {
                skipped_non_utf8 += 1;
                continue;
            };
            tested += 1;

            let reading = seeds[idx].reading;
            let started = Instant::now();
            let Attempt {
                outcome, detail, ..
            } = legs.count(attempt(src, reading, render, &mut last_input));
            slow.track(started.elapsed(), self.slow_budget_ms, || {
                format!("iter {iteration} · {}", seeds[idx].display)
            });

            match outcome {
                Outcome::Checked(F1Outcome::Rejected) => rejected += 1,
                Outcome::Checked(F1Outcome::Ok) => {
                    ok += 1;
                    if self.evolve && seeds.len() < evolve_cap {
                        // The evolved seed gets its own stream, keyed by its
                        // synthetic display name (unique per origin iteration).
                        let display = format!("{}·evolved@i{iteration}", seeds[idx].display);
                        let rng = Rng::new(stream_seed(self.seed, &display));
                        evolved += 1;
                        seeds.push(Seed {
                            display,
                            bytes: mutated,
                            reading,
                            rng,
                        });
                    }
                }
                finding => {
                    found.record(
                        finding,
                        detail,
                        Some(iteration),
                        &seeds[idx].display,
                        reading,
                        src,
                    );
                    // Only HARD findings stop the run early — soft ones (render-
                    // model-noisy structural divergences) are counted, not fatal.
                    if self.max_findings > 0 && found.hard >= self.max_findings {
                        break;
                    }
                }
            }
        }

        // Shrink hard findings while the custom panic hook is still installed
        // (minimizing a panic finding re-panics per probe).
        if self.minimize {
            for f in &mut found.hard_store {
                f.input = minimize(&f.input, f.reading, render, f.outcome, &mut last_input);
            }
        }

        drop(hook);
        last_input.cleanup();

        let all: Vec<&Finding> = found
            .hard_store
            .iter()
            .chain(found.soft_store.iter())
            .collect();
        self.dump_findings(&all);
        let stats = Stats {
            tested,
            skipped_unreadable,
            skipped_non_utf8,
            rejected,
            ok,
            evolved,
            hard_count: found.hard,
            soft_count: found.soft,
            reflow_paths,
            slow_count: slow.count,
            slow: slow.store,
            legs,
        };
        self.report(&stats, &found.hard_store, &found.soft_store)?;

        // The extra legs' floors, after the report so its counts are on screen: a leg
        // that graded nothing must not read as a clean run. Locations grades every
        // accepted input, so zero means nothing parsed; the strip owes output only when
        // the run had TypeScript seeds to strip, and the imports leg records only when it
        // had TypeScript or Svelte seeds.
        check_graded_nonzero(
            stats.legs.locations,
            "inputs written through the locations wire",
        )?;
        if has_ts_seeds {
            check_graded_nonzero(
                stats.legs.stripped,
                "TypeScript inputs the type strip stripped",
            )?;
            check_graded_nonzero(
                stats.legs.stripped_module,
                "TypeScript inputs the type strip stripped at the module goal",
            )?;
        }
        if has_imports_seeds {
            check_graded_nonzero(
                stats.legs.imports,
                "TypeScript and Svelte inputs whose import records were collected",
            )?;
        }
        check_graded_nonzero(stats.legs.taped, "inputs whose direct tape was written")?;
        Ok(())
    }

    /// Write each finding's input to `--dump-dir` (if set) for reproduction.
    fn dump_findings(&self, findings: &[&Finding]) {
        let Some(dir) = &self.dump_dir else {
            return;
        };
        for (n, f) in findings.iter().enumerate() {
            let name = format!(
                "finding_{n:03}_{}.{}",
                f.outcome.label(),
                dump_extension(f.reading)
            );
            let path = PathBuf::from(dir).join(name);
            if let Err(e) = std::fs::write(&path, &f.input) {
                eprintln!("warning: could not write {}: {e}", path.display());
            }
        }
    }

    /// Whether the run fails the process: always on a HARD finding; on a soft
    /// (structural_divergence) finding only under `--strict`.
    fn is_fail(&self, stats: &Stats) -> bool {
        stats.hard_count > 0 || (self.strict && stats.soft_count > 0)
    }

    fn report(&self, stats: &Stats, hard: &[Finding], soft: &[Finding]) -> Result<(), CliError> {
        let fail = self.is_fail(stats);

        if self.json {
            let findings_json: Vec<serde_json::Value> = hard
                .iter()
                .chain(soft.iter())
                .map(|f| {
                    serde_json::json!({
                        "iteration": f.iteration,
                        "outcome": f.outcome.label(),
                        "hard": f.outcome.is_hard(),
                        "parser": f.reading.parser.name(),
                        "seed": f.seed_path,
                        "detail": f.detail,
                        "input": f.input,
                    })
                })
                .collect();
            let slow_json: Vec<serde_json::Value> = stats
                .slow
                .iter()
                .map(|(origin, ms)| serde_json::json!({ "origin": origin, "ms": ms }))
                .collect();
            let out = serde_json::json!({
                "seed": self.seed,
                "iterations": self.iterations,
                "tested": stats.tested,
                "skipped_unreadable": stats.skipped_unreadable,
                "skipped_non_utf8": stats.skipped_non_utf8,
                "rejected": stats.rejected,
                "ok": stats.ok,
                "locations_graded": stats.legs.locations,
                "strip_graded": stats.legs.stripped,
                "strip_module_graded": stats.legs.stripped_module,
                "imports_graded": stats.legs.imports,
                "tape_graded": stats.legs.taped,
                "evolved": stats.evolved,
                "hard_findings": stats.hard_count,
                "soft_findings": stats.soft_count,
                "pristine_reflow": stats.reflow_paths.count(),
                "pristine_reflow_paths": stats.reflow_paths.sample(),
                "slow_budget_ms": self.slow_budget_ms,
                "slow_count": stats.slow_count,
                "slow": slow_json,
                "strict": self.strict,
                "findings": findings_json,
            });
            super::print_json_pretty(&out);
            return if fail { Err(CliError::Failed) } else { Ok(()) };
        }

        println!(
            "fuzz — seed {} · {} iterations · {} tested ({} unreadable, {} non-UTF-8 skipped)\n",
            self.seed,
            self.iterations,
            stats.tested,
            stats.skipped_unreadable,
            stats.skipped_non_utf8
        );
        println!(
            "  {:>7}  rejected (parser cleanly refused — fine)",
            stats.rejected
        );
        println!("  {:>7}  ok (parsed, idempotent, reparses equal)", stats.ok);
        println!(
            "  {:>7}  written through the locations wire (no panic)",
            stats.legs.locations
        );
        println!(
            "  {:>7}  stripped by the type strip (no panic, contract + idempotence held)",
            stats.legs.stripped
        );
        println!(
            "  {:>7}  stripped at the module goal (one verdict, still a module, imports kept)",
            stats.legs.stripped_module
        );
        println!(
            "  {:>7}  import records collected (no panic, the records' contract held)",
            stats.legs.imports
        );
        println!(
            "  {:>7}  direct tapes written (no panic, each printed back to its wire)",
            stats.legs.taped
        );
        if self.evolve {
            println!(
                "  {:>7}  accepted mutants evolved into the seed pool",
                stats.evolved
            );
        }
        println!(
            "  {:>7}  seed files that reflow structurally when formatted, as authored\n           (not a failure — see below)",
            stats.reflow_paths.count()
        );
        println!(
            "  {:>7}  HARD findings (panic / locations_panic / strip_panic / strip_contract /\n           imports_panic / imports_contract / tape_panic / tape_direct /\n           format_error / unreparseable / node_loss / leaf_value_corruption /\n           non_idempotent)",
            stats.hard_count
        );
        println!(
            "  {:>7}  soft findings (structural_divergence — see below)\n",
            stats.soft_count
        );

        if !hard.is_empty() {
            println!("✗ HARD findings (real bugs):\n");
            for f in hard {
                print_finding(f);
            }
            println!();
        }

        if stats.soft_count > 0 {
            println!(
                "○ {} soft structural_divergence finding(s) — format output reparses but the",
                stats.soft_count
            );
            println!(
                "  structural skeleton differs. Over Svelte this is largely render-model noise;"
            );
            println!(
                "  confirm the real ones with `roundtrip_audit --canonical-all <dumped-input>`."
            );
            if self.strict {
                println!("  (--strict: counted as failures.)");
            }
            // Show a few examples (they need triage, not a wall of them).
            for f in soft.iter().take(5) {
                print_finding(f);
            }
            if soft.len() > 5 {
                println!(
                    "  … and {} more (pass --dump-dir to write every stored finding)",
                    soft.len() - 5
                );
            }
            println!();
        }

        if !stats.reflow_paths.is_empty() {
            println!(
                "○ {} seed file(s) whose format reflows the structural skeleton, AS AUTHORED.",
                stats.reflow_paths.count()
            );
            println!(
                "  Not a run failure: over tests/fixtures the `unformatted_*` seeds reflow by"
            );
            println!(
                "  design, and structural reparse is roundtrip_audit's gate (it has the canonical"
            );
            println!(
                "  confirmation this compare lacks). Over a REAL-CODE corpus there are no such"
            );
            println!("  seeds — triage each with `roundtrip_audit --canonical-all <path>`:");
            for line in stats.reflow_paths.sample_lines("    ") {
                println!("{line}");
            }
            println!();
        }

        if stats.slow_count > 0 {
            println!(
                "○ {} attempt(s) over the --slow-budget-ms wall-clock budget ({} ms) — not a",
                stats.slow_count, self.slow_budget_ms
            );
            println!(
                "  failure (debug-build timing is noisy), but a NEW exponential-rebuild instance"
            );
            println!(
                "  shows up here first (build_fanout_audit guards only the known synthetic axes):"
            );
            for (origin, ms) in &stats.slow {
                println!("    {ms:>6} ms  {origin}");
            }
            if stats.slow_count > stats.slow.len() {
                println!("    … and {} more", stats.slow_count - stats.slow.len());
            }
            println!();
        }

        if self.dump_dir.is_none() && (!hard.is_empty() || !soft.is_empty()) {
            println!("(pass --dump-dir DIR to write each failing input for reproduction)");
        }

        if fail {
            return Err(CliError::Failed);
        }
        // Not a failure ⇒ no HARD findings by construction (`is_fail` fails on any).
        println!("✓ no hard findings — no panics, all accepted inputs idempotent + reparseable");
        Ok(())
    }
}

/// Print one finding line (kind, provenance, panic message, input preview).
fn print_finding(f: &Finding) {
    let origin = match f.iteration {
        Some(i) => format!("iter {i}"),
        None => "as authored".to_string(),
    };
    println!(
        "  [{}] {} · {} · seed {}",
        f.outcome.label(),
        origin,
        f.reading.parser.name(),
        f.seed_path
    );
    if let Some(detail) = &f.detail {
        println!("      {detail}");
    }
    println!("      input: {}", preview(&f.input));
}

/// Run stats threaded into the report.
struct Stats {
    tested: usize,
    /// Seed files the resolution found but the read failed on — never fuzzed.
    skipped_unreadable: usize,
    skipped_non_utf8: usize,
    rejected: usize,
    ok: usize,
    /// Accepted mutants fed back into the seed pool (`--evolve` only).
    evolved: usize,
    hard_count: usize,
    soft_count: usize,
    /// Pristine seeds whose formatting reflows the whitespace skeleton — an exact count and a
    /// bounded path sample. Not a run failure (the `unformatted_*` fixtures reflow by design),
    /// but reported with paths — over a real-code corpus every one wants triage.
    reflow_paths: CappedPaths,
    /// Attempts over the `--slow-budget-ms` wall-clock budget.
    slow_count: usize,
    /// `(origin, elapsed ms)` behind `slow_count`, capped at [`SLOW_STORE_CAP`].
    slow: Vec<(String, u128)>,
    /// What the extra legs graded.
    legs: LegCounts,
}

/// A single-line, length-capped preview of a (possibly multi-line) mutant.
fn preview(input: &str) -> String {
    let one_line: String = input
        .chars()
        .map(|c| if c == '\n' { '⏎' } else { c })
        .collect();
    super::truncate_chars_counted(&one_line, 120)
}

#[cfg(test)]
mod tests {
    use super::{EmbeddedSeeds, LastInput, attempt, embedded_bodies};
    use crate::format_source::seed_reading;

    /// Every leg that takes the seed's reading takes its dialect. TypeScript ends a type argument
    /// list at the first statement's `>` and refuses the operand after it, so a leg that read this
    /// JS as TypeScript would grade nothing; and the second statement's reprint is a generic call
    /// in TypeScript, so a check that read the output as TypeScript would find a change. The strip
    /// reads TypeScript alone, so it is the leg that does refuse.
    #[test]
    fn every_leg_reads_a_js_seed_as_js() {
        let source = "f(a < b, c >\n d);\ng(a < b, c > (d, e));\n";
        let mut last = LastInput::new();
        let js = attempt(source, seed_reading("a.js"), true, &mut last);
        let ts = attempt(source, seed_reading("a.ts"), true, &mut last);
        last.cleanup();
        assert_eq!(js.outcome.label(), "ok", "{:?}", js.detail);
        assert_eq!(
            [js.locations, js.imports, js.taped, js.stripped.unset],
            [true, true, true, false]
        );
        assert_eq!(ts.outcome.label(), "rejected");
        assert_eq!([ts.locations, ts.imports, ts.taped], [false; 3]);
    }

    /// The bodies are the text between the tags, exactly — the seed a standalone parse
    /// of the language receives.
    #[test]
    fn embedded_bodies_are_the_text_between_the_tags() {
        let src = "<script module>export const m = 1;</script>\n\
                   <script lang=\"ts\">\n\tlet a: T = 1;\n</script>\n\
                   <p>x</p>\n<style>\n\tp { color: red; }\n</style>\n";
        assert_eq!(
            embedded_bodies(src, EmbeddedSeeds::Ts),
            vec![
                ("#script", "\n\tlet a: T = 1;\n".to_string()),
                ("#module", "export const m = 1;".to_string()),
            ]
        );
        assert_eq!(
            embedded_bodies(src, EmbeddedSeeds::Css),
            vec![("#style", "\n\tp { color: red; }\n".to_string())]
        );
    }

    /// An empty body, or a document tsv cannot parse, gives no seed.
    #[test]
    fn empty_or_unparseable_documents_give_no_bodies() {
        assert!(embedded_bodies("<script></script><style> </style>", EmbeddedSeeds::Ts).is_empty());
        assert!(embedded_bodies("<style> </style>", EmbeddedSeeds::Css).is_empty());
        assert!(embedded_bodies("{#if", EmbeddedSeeds::Ts).is_empty());
    }
}
