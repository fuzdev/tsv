//! Verbatim audit — every format with the parser's verbatim proofs against one without them.
//!
//! ## Why this exists
//!
//! A format's TypeScript parse proves that a one-line statement, or an object's property on a
//! line of its own, prints as its own source, and the printer then emits the slice (`tsv_ts`'s `parser/verbatim.rs`). The proof restates, token
//! by token, what the printer would have done. A printer rule it doesn't know is **wrong output
//! with nothing to notice it**: the output is still valid, still its own fixed point, and a
//! fixture sees it only if one holds that very shape.
//!
//! So the printer is the oracle here. Each input is formatted with the proofs and without them
//! (`tsv_lang::verbatim_probe`), and the two must be the same bytes.
//!
//! ## What it formats
//!
//! Every seed file, and then each distinct one-line statement of those files and of [`SHAPES`],
//! alone: as it is, with a space taken from or put in each of its gaps in turn ([`regap`]), and
//! through `--mutations` seeded variations. [`PROPERTY_SHAPES`] get the same in the objects of
//! [`PROPERTY`]. Each varies what a proof rests on:
//!
//! - **its tokens** ([`mutate`]): gaps added and taken, operators and operands swapped in,
//!   contextual keywords as names, pairs, literals in every spelling;
//! - **its indent and width** ([`Host`]): nested in bodies, a template's `${…}` among them, whose
//!   indent is its text's, and padded to land within a few columns of the print width;
//! - **its line** ([`BEFORE`], [`AFTER`]): comments, stray `;`, and the spaces outside ASCII;
//! - **its language**: the JS dialect, and a Svelte `<script>`.
//!
//! Three faults a random variation seldom meets are searched whole instead ([`margins`]): each
//! thing that can share a statement's line, each host, and each indent of a template's text, at
//! every width around the limit.
//!
//! The statements over several lines that a file's print holds at its margin, and those of
//! [`LINES`], go through `--lines` variations of their lines ([`vary_lines`]): a proven line stands
//! among others there, in a layout its neighbors settle.
//!
//! And each file adds `--programs` generated ones ([`program`]), for what one varied statement in
//! a fixed host can't show: a rule that needs several parts together, a statement that changes
//! its neighbour or the one around it, and a body in an unusual place. They hold generated
//! statements and the file's own, several to a body, in hosts nested at random.
//!
//! The variations of a statement depend on it and `--seed` alone, so a run is repeatable
//! whatever the job count.

use argh::FromArgs;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Mutex;

use tsv_cli::cli::input::{ParserType, SourceReading};
use tsv_lang::{FxHashSet, FxHasher, PRINT_WIDTH, verbatim_probe};

use crate::audit::panic_hook::SuppressedPanicHook;
use crate::audit::parallel::run_pool;
use crate::audit::vacuity::check_graded_nonzero;
use crate::cli::CliError;
use crate::format_source::{format_source, seed_reading};

use super::fuzz::Rng;
use super::profile::{is_input_invalid_fixture, is_svelte, is_ts_family, resolve_seed_files_named};

/// How many findings are printed in full.
const SHOWN: usize = 20;

/// Audit that printing a statement from the parser's verbatim proof gives what building its doc
/// gives.
///
/// Defaults to `tests/fixtures`. TypeScript-family and Svelte files only.
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "verbatim_audit")]
pub struct VerbatimAuditCommand {
    /// variations of each distinct one-line statement (default: 24)
    #[argh(option, default = "24")]
    mutations: usize,

    /// generated programs for each file (default: 4)
    #[argh(option, default = "4")]
    programs: usize,

    /// variations of each statement over several lines (default: 12)
    #[argh(option, default = "12")]
    lines: usize,

    /// seed of the variations (default: 0)
    #[argh(option, default = "0")]
    seed: u64,

    /// format each file whole and nothing else: no statement of its own, no generated program
    #[argh(switch)]
    whole: bool,

    /// worker threads (default: all cores)
    #[argh(option)]
    jobs: Option<usize>,

    /// cap the number of files audited (0 = unlimited)
    #[argh(option, default = "0")]
    limit: usize,

    /// file paths / directories (default: tests/fixtures)
    #[argh(positional)]
    paths: Vec<String>,
}

#[derive(Default)]
struct Tally {
    files: usize,
    statements: usize,
    /// Inputs both ways formatted.
    compared: usize,
    /// Of those, the ones that printed a statement from a proof.
    proven: usize,
    wrong: usize,
    /// Statements whose printed indent was held to the proof's bound on it.
    indents: usize,
    findings: Vec<Finding>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Finding {
    source: String,
    built: String,
    proven: String,
}

impl Tally {
    fn merge(&mut self, other: Self) {
        self.files += other.files;
        self.statements += other.statements;
        self.compared += other.compared;
        self.proven += other.proven;
        self.wrong += other.wrong;
        self.indents += other.indents;
        self.findings.extend(other.findings);
        // the shortest, whichever worker met them
        self.findings
            .sort_by(|a, b| (a.source.len(), a).cmp(&(b.source.len(), b)));
        self.findings.dedup();
        self.findings.truncate(SHOWN);
    }

    /// Format `source` both ways and record how the two compare.
    fn compare(&mut self, source: &str, reading: SourceReading) {
        // a panic either way is the fuzzer's to report
        let format = |proofs: bool| {
            verbatim_probe::set_proofs(proofs);
            let result = catch_unwind(AssertUnwindSafe(|| format_source(source, reading).ok()));
            verbatim_probe::set_proofs(true);
            result.ok().flatten()
        };
        let built = format(false);
        self.compared += usize::from(built.is_some());
        let before = verbatim_probe::emitted();
        let mut proven = None;
        let bounds = verbatim_probe::indents(|| proven = format(true));
        self.proven += usize::from(verbatim_probe::emitted() > before);
        if proven == built {
            let Some(output) = &built else { return };
            let Some(deeper) = self.past_bound(&bounds, source, output, reading) else {
                return;
            };
            proven = Some(deeper);
        }
        let shown = |output: Option<String>| output.unwrap_or_else(|| "(refused)\n".to_string());
        self.wrong += 1;
        let finding = Self {
            findings: vec![Finding {
                source: source.to_string(),
                built: shown(built),
                proven: shown(proven),
            }],
            ..Self::default()
        };
        self.merge(finding);
    }

    /// Hold each statement's indent in `output` to the bound its source's parse put on it, for
    /// the widths no input happens to have. The first statement past its own, described.
    fn past_bound(
        &mut self,
        bounds: &BTreeMap<u32, u32>,
        source: &str,
        output: &str,
        reading: SourceReading,
    ) -> Option<String> {
        if !output.contains("\n\t\t") {
            return None;
        }
        let printed = verbatim_probe::indents(|| {
            let _ = catch_unwind(AssertUnwindSafe(|| format_source(output, reading).ok()));
        });
        // a statement is paired with its print by its place among them, and a frozen one keeps its
        // indent
        if printed.len() != bounds.len()
            || (output.contains("format-ignore") || output.contains("prettier-ignore"))
        {
            return None;
        }
        // a Svelte document's scripts print ahead of its template, whose snippets hold statements
        // too: one that moves pairs none of them
        if source
            .rfind("<script")
            .is_some_and(|at| source[..at].contains("{#snippet"))
        {
            return None;
        }
        for (bound, start) in bounds.values().zip(printed.keys()) {
            let head = output.get(..*start as usize)?;
            let indent = &head[head.rfind('\n').map_or(0, |at| at + 1)..];
            if !indent.bytes().all(|b| matches!(b, b'\t' | b' ')) {
                continue;
            }
            let columns = indent
                .bytes()
                .map(|b| if b == b'\t' { 2 } else { 1 })
                .sum::<u32>();
            self.indents += 1;
            if columns > *bound {
                let line = output[*start as usize..].lines().next().unwrap_or_default();
                return Some(format!(
                    "(the bound is {bound} columns, the indent {columns}, of)\n{line}\n"
                ));
            }
        }
        None
    }
}

impl VerbatimAuditCommand {
    pub(crate) fn run(self) -> Result<(), CliError> {
        let files = resolve_seed_files_named(
            &self.paths,
            self.limit,
            "TypeScript-family or Svelte files",
            |p| (is_ts_family(p) || is_svelte(p)) && !is_input_invalid_fixture(p),
        )?;
        let mut shapes = Tally::default();
        // the shapes' share of the work runs on this thread, beside no worker of its own
        if !self.whole {
            let _hook = SuppressedPanicHook::install();
            margins(&mut shapes);
            for shape in SHAPES {
                for before in BEFORE {
                    let source = format!("{before}{shape}");
                    shapes.compare(&source, ParserType::TypeScript.into());
                }
                for after in AFTER {
                    let source = format!("{shape}{after}");
                    shapes.compare(&source, ParserType::TypeScript.into());
                }
                let mutations = SHAPE_MUTATIONS * self.mutations;
                self.audit_line(shape, STATEMENT, mutations, &mut shapes);
            }
            for shape in PROPERTY_SHAPES {
                for slot in PROPERTY {
                    for before in BEFORE {
                        let source = format!("{}{before}{shape}{}", slot.open, slot.close);
                        shapes.compare(&source, ParserType::TypeScript.into());
                    }
                    for after in AFTER {
                        let source = format!("{}{shape}{after}{}", slot.open, slot.close);
                        shapes.compare(&source, ParserType::TypeScript.into());
                    }
                }
                let mutations = SHAPE_MUTATIONS * self.mutations;
                self.audit_line(shape, PROPERTY, mutations, &mut shapes);
            }
            for shape in LINES {
                self.audit_lines(shape, 20 * SHAPE_MUTATIONS * self.lines, &mut shapes);
            }
        }
        let seen = Mutex::new(FxHashSet::default());
        let mut tally = {
            let _hook = SuppressedPanicHook::install();
            run_pool(
                &files,
                self.jobs,
                |path, tally| self.audit_file(path, &seen, tally),
                Tally::merge,
            )?
        };
        tally.merge(shapes);

        println!(
            "verbatim audit — {} files and {} distinct statements and properties: {} inputs compared, \
             {} of them printed from a proof, {} indents held to their bound",
            tally.files, tally.statements, tally.compared, tally.proven, tally.indents
        );
        for finding in &tally.findings {
            println!(
                "\n--- source\n{}\n--- built\n{}--- from the proof\n{}",
                finding.source, finding.built, finding.proven
            );
        }
        // the floor under the verdict: with no proof used, the two formats are one path
        check_graded_nonzero(tally.proven, "inputs printed from a proof")?;
        if tally.wrong == 0 {
            println!("✓ a proof prints what the doc prints");
            return Ok(());
        }
        println!(
            "\n✗ {} input(s) print otherwise from a proof (the {} shortest above). The parser's \
             proof is missing a rule of the printer's: crates/tsv_ts/src/parser/verbatim.rs",
            tally.wrong,
            tally.findings.len()
        );
        Err(CliError::Failed)
    }

    fn audit_file(&self, path: &Path, seen: &Mutex<FxHashSet<String>>, tally: &mut Tally) {
        let Ok(source) = std::fs::read_to_string(path) else {
            return;
        };
        tally.files += 1;
        tally.compare(&source, seed_reading(path));
        if self.whole {
            return;
        }
        let mut hasher = FxHasher::default();
        (path, self.seed).hash(&mut hasher);
        let mut rng = Rng::new(hasher.finish());
        let own: Vec<&str> = source
            .lines()
            .map(str::trim)
            .filter(|line| is_statement(line))
            .collect();
        for _ in 0..self.programs {
            tally.compare(&program(&own, &mut rng), ParserType::TypeScript.into());
        }
        for lines in statements_over_lines(&source, seed_reading(path)) {
            if seen.lock().is_ok_and(|mut seen| seen.insert(lines.clone())) {
                self.audit_lines(&lines, self.lines, tally);
            }
        }
        for line in source.lines() {
            let line = line.trim();
            let (line, slots) = if is_statement(line) {
                (line, STATEMENT)
            } else if let Some(property) = as_property(line) {
                (property, PROPERTY)
            } else {
                continue;
            };
            // `lock` fails only once another worker has panicked, which fails the run
            if !seen
                .lock()
                .is_ok_and(|mut seen| seen.insert(line.to_string()))
            {
                continue;
            }
            self.audit_line(line, slots, self.mutations, tally);
        }
    }

    /// `lines` is a statement over several lines, as it prints at the margin.
    fn audit_lines(&self, lines: &str, variations: usize, tally: &mut Tally) {
        tally.statements += 1;
        for host in STATEMENT.iter().chain(HOSTS) {
            tally.compare(
                &format!("{}{lines}{}", host.open, host.close),
                ParserType::TypeScript.into(),
            );
        }
        let mut hasher = FxHasher::default();
        (lines, self.seed).hash(&mut hasher);
        let mut rng = Rng::new(hasher.finish());
        for _ in 0..variations {
            let (source, reading) = vary_lines(lines, &mut rng);
            tally.compare(&source, reading);
        }
    }

    fn audit_line(&self, line: &str, slots: &[Host], mutations: usize, tally: &mut Tally) {
        tally.statements += 1;
        let Host { open, close, .. } = slots[0];
        tally.compare(
            &format!("{open}{line}{close}"),
            ParserType::TypeScript.into(),
        );
        regap(line, |line| {
            tally.compare(
                &format!("{open}{line}{close}"),
                ParserType::TypeScript.into(),
            );
        });
        let mut hasher = FxHasher::default();
        (line, self.seed).hash(&mut hasher);
        let mut rng = Rng::new(hasher.finish());
        for _ in 0..mutations {
            let (source, reading) = vary(line, slots, &mut rng);
            tally.compare(&source, reading);
        }
    }
}

/// The statements over several lines a file's print holds at its margin, or at a Svelte script's.
fn statements_over_lines(source: &str, reading: SourceReading) -> Vec<String> {
    verbatim_probe::set_proofs(false);
    let printed = catch_unwind(AssertUnwindSafe(|| format_source(source, reading).ok()));
    verbatim_probe::set_proofs(true);
    let Some(printed) = printed.ok().flatten() else {
        return Vec::new();
    };
    let margin = usize::from(printed.contains("<script"));
    let mut found = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    for line in printed.lines().chain([";"]) {
        // a line short of the margin is the document's own, not a script's
        let line = line
            .get(margin..)
            .or_else(|| line.is_empty().then_some(""))
            .unwrap_or(";");
        if line.is_empty() || line.starts_with(['\t', '}', ')', ']']) {
            lines.push(line);
            continue;
        }
        while lines.last().is_some_and(|last| last.is_empty()) {
            lines.pop();
        }
        if (2..=MOST_LINES).contains(&lines.len())
            && lines.last().is_some_and(|last| last.ends_with([';', '}']))
        {
            found.push(lines.join("\n"));
        }
        lines.clear();
        lines.push(line);
    }
    found
}

/// The lines of the longest statement the audit varies.
const MOST_LINES: usize = 60;

/// Whether a file's line reads as a whole statement.
fn is_statement(line: &str) -> bool {
    line.len() >= 3 && line.ends_with(';') && !line.starts_with(['*', '/', '<', '}'])
}

/// The `key: value` a line holds, without the comma behind it.
fn as_property(line: &str) -> Option<&str> {
    let line = line.strip_suffix(',').unwrap_or(line);
    let key = line.split_once(": ")?.0;
    let is_key = key.bytes().all(|b| is_word(b) || b"'\"[]-. ".contains(&b));
    (is_key && !line.ends_with(['{', '(', '[', '>', ';'])).then_some(line)
}

/// Properties the proof has a rule of its own for, as [`SHAPES`].
const PROPERTY_SHAPES: &[&str] = &[
    "a: b",
    "a: b.c(d, { e: f })",
    "'a-b': c",
    "'a': c",
    "1: a",
    "0x1: a",
    "[a]: b",
    "[a.b(c)]: d",
    "a: (b, c)",
    "a: (b) => c",
    "a: (b) => ({ c })",
    "a: async () => {}",
    "a: () => {}",
    "a: function () {}",
    "a: class {}",
    "a: b ? c : d",
    "a: b % c ? d : e",
    "a: { b: c }",
    "a: { b, c: { d } }",
    "a: { b: { c: {} } }",
    "a: ({ b: { c } } = d)",
    "a: ({ b: { c } }) => d",
    "a: {}",
    "'a-b': { c: 'd' }",
    "'a b': { 'c.d': 'e' }",
    "'1a': b",
    "'': b",
    "'\u{e9}': b",
    "'a-\u{e9}': b",
    "a: [b, c]",
    "a: [{ b }, { c }]",
    "a: b = c",
    "a: (b = c)",
    "a: b as C",
    "a: b satisfies C",
    "a: <B>c",
    "a: b!",
    "a: `b${c}`",
    "a: `b${c}\nd`",
    "a: b`c`",
    "a: b && c",
    "a: b && c || d",
    "a: b < c",
    "a: b<C>(d)",
    "a: b > (c)",
    "a: -b",
    "a: await b",
    "a: 'b'",
    "a: 'b\\'c'",
    "a: b.c().d()",
    "a: b.c().d().e()",
    "a: b.c((d) => e, f)",
    "a: new B(c)",
    "a: import('b')",
    "a: 1.0",
    "async: a",
    "get: a",
    "default: a",
    "new: a",
    "in: a",
    "as: a",
    "...a",
    "a = b",
    "get a() { return b; }",
];

/// Statements the proof has a rule of its own for, each of which few files hold. They get
/// [`SHAPE_MUTATIONS`] times the variations of a file's.
const SHAPES: &[&str] = &[
    "type A = (a) => a is B;",
    "type A = (a) => a is [B];",
    "type A = (a) => asserts a is -1;",
    "let a = (b): b is 'c' => d;",
    "type A = this is B;",
    "type A = keyof B;",
    "type A = readonly B[];",
    "type A = with[B];",
    "type A = B & default[C][D];",
    "type A = B<const[C]>;",
    "x = a as const;",
    "x = <A<B>>[c];",
    "foo(a, <A<B>>[c]);",
    "return <A<B<C>>>{ d };",
    "x = <A>b;",
    "a<B<C>>(d);",
    "a<B>()<C>(d);",
    "import * as a from 'a';",
    "import a, { b } from 'a';",
    "import a from 'a' with { type: 'b' };",
    "a = { b(): C { return d; } };",
    "a = { b(): void { c(); } };",
    "a = { get b(): C.D { return e; } };",
    "a = { b(c): c is D { e; } };",
    "foo({ b(): this { c; } });",
    "a = { b(): C {} };",
    "const { a, b } = c;",
    "const { a: { b } } = c;",
    "({ a: { b } } = c);",
    "foo(({ a: { b } }) => c);",
    "x = { a: { b: 1 } };",
    "x = { 'a-b': { 'c-d': 1 } };",
    "x = { 'a': b };",
    "type A = { 'a-b': c };",
    "const { 'a-b': c } = d;",
    "import { 'a-b' as c } from 'd';",
    "import { 'a' as b, 'c' as d } from 'e';",
    "export { 'a-b' } from 'c';",
    "export { 'a' as 'b', c as 'd' } from 'e';",
    "x = { a: { b: {} }, 'c-d': e };",
    "foo({ a: { b }, 'c-d': {} });",
    "foo(a, { b: { c: d } });",
    "x = a ? { b: { c } } : { d: {} };",
    "x = { 'a-b'() {} };",
    "({ a: { b: c }, 'd-e': f } = g);",
    "({ 'a-b': { c } } = d);",
    "[{ a: { b } }] = c;",
    "for ({ a: { b } } of c) d;",
    "x = ({ a: { b } }, c) => d;",
    "x = a[{ b: { c } }];",
    "foo((a) => b, (c) => d);",
    "foo((a) => (b) => c);",
    "x = [[a, b], [c, d]];",
    "x = [{ a, b }, { c, d }];",
    "a.b().c().d();",
    "a(b)[c]<T>(d).e(!f || g);",
    "a()[b]<T>(c)[d]<T>(e || f);",
    "a.b(c).d(() => e).f();",
    "f << T>(a: T) => b>(c);",
    "f<<T>(a: T) => b>(c);",
    "x = new A << T>(a: T) => b>(c);",
    "let a: B << T>() => C>;",
    "type A = B << T>() => C>;",
    "do {} while (a) as [b];",
    "do {} while (a) as -b;",
    "do {} while (a) satisfies `b`;",
    "do {} while (a) typeof b;",
    "a[0].b().c[1].d();",
    "x = a && b || c;",
    "x = a % b * c;",
    "x = a ? b : c;",
    "x = (a, b);",
    "x = -(-a);",
    "x = new (a())();",
    "x = `a${b}c${`d${e}`}`;",
    "x = a`b${c}`;",
    "export const a = b, c = d;",
    "let a, b;",
    "for (const a of b) c;",
    "'a' + b;",
    "-a;",
    "do {} while (a) -b;",
    "+a;",
    "++a;",
    "a++;",
    "[a] = b;",
    "`a`;",
];

const SHAPE_MUTATIONS: usize = 50;

/// `line` with each of its gaps changed in turn: a space taken out, or one put in.
fn regap(line: &str, mut each: impl FnMut(&str)) {
    let bytes = line.as_bytes();
    for at in 1..bytes.len() {
        if !line.is_char_boundary(at) || (is_word(bytes[at - 1]) && is_word(bytes[at])) {
            continue;
        }
        let (head, tail) = line.split_at(at);
        match tail.strip_prefix(' ') {
            Some(tail) => each(&format!("{head}{tail}")),
            None => each(&format!("{head} {tail}")),
        }
    }
}

/// One statement at every width around the limit, in every host, beside everything that can
/// share its line, and in a template at every indent of its text.
fn margins(tally: &mut Tally) {
    let plain = |width: usize| format!("foo({}, b);", "w".repeat(width.saturating_sub(9)));
    let tabbed = |width: usize| {
        let tabs = "\t".repeat(8);
        format!("foo({}, '{tabs}');", "w".repeat(width.saturating_sub(26)))
    };
    let mut compare = |source: &str| tally.compare(source, ParserType::TypeScript.into());
    for near in 0..30 {
        let width = PRINT_WIDTH + 2 - near;
        let statement = plain(width);
        for before in BEFORE {
            compare(&format!("{before}{statement}"));
        }
        for after in AFTER {
            compare(&format!("{statement}{after}"));
        }
        compare(&tabbed(width));
        for slot in PROPERTY {
            let width = width - 2 * slot.levels;
            let [plain, tabbed] = [plain(width - 2), tabbed(width - 2)]
                .map(|statement| format!("a: {}", statement.trim_end_matches(';')));
            for line in [&plain, &tabbed] {
                compare(&format!("{}{line}{}", slot.open, slot.close));
                // in a body too, where its own statement is no wider
                let Host { open, close, .. } = HOSTS[near % HOSTS.len()];
                compare(&format!("{open}{}{line}{}{close}", slot.open, slot.close));
            }
            for before in BEFORE {
                compare(&format!("{}{before}{plain}{}", slot.open, slot.close));
            }
            for after in AFTER {
                compare(&format!("{}{plain}{after}{}", slot.open, slot.close));
                compare(&format!(
                    "{}{plain},{after}{}",
                    slot.open,
                    slot.close.trim_start_matches(',')
                ));
            }
        }
        for host in HOSTS {
            for statement in [
                plain(width.saturating_sub(2 * host.levels)),
                tabbed(width.saturating_sub(2 * host.levels)),
            ] {
                compare(&format!("{}{statement}{}", host.open, host.close));
            }
        }
        for indent in 0..50 {
            let statement = plain(width.saturating_sub(indent));
            let text = " ".repeat(indent);
            // a later `${…}` on the line takes the line's indent too
            for lead in ["", "a ${b} ", "${`${c}`} "] {
                compare(&format!(
                    "x = `\n{text}{lead}${{() => {{\n{statement}\n}}}}`;"
                ));
            }
        }
    }
}

/// A body a statement is put in, and the levels of indent it stands at there.
struct Host {
    open: &'static str,
    close: &'static str,
    levels: usize,
}

const fn host(open: &'static str, close: &'static str, levels: usize) -> Host {
    Host {
        open,
        close,
        levels,
    }
}

const HOSTS: &[Host] = &[
    host("function f() {\n", "\n}", 1),
    host("async function* f() {\n", "\n}", 1),
    host("if (a) {\n", "\n} else b();", 1),
    host("class A {\nm() {\n", "\n}\n}", 2),
    host("class A {\nstatic {\n", "\n}\n}", 2),
    host("switch (a) {\ncase 1:\n", "\n}", 2),
    host("switch (a) {\ncase 1: {\n", "\n}\n}", 2),
    host("foo(() => {\n", "\n});", 1),
    host("foo(a, (b) => {\n", "\n});", 1),
    host("foo((b) => {\n", "\n}, a);", 1),
    host("const x = {\na: {\nb: () => {\n", "\n}\n}\n};", 3),
    host("const x = a ? () => {\n", "\n} : b;", 1),
    host("a.b().c((d) => {\n", "\n}).e().f((g) => h(g));", 2),
    host(
        "const x = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa || (() => {\n",
        "\n})();",
        1,
    ),
    host("x = (a) => (b) => (c) => {\n", "\n};", 1),
    host("const x = { ...(a && { b() {\n", "\n} }) };", 1),
    host("label: for (const a of b) {\n", "\n}", 1),
    host("namespace A {\n", "\n}", 1),
    host("try {\n", "\n} catch {}", 1),
    host("do {\n", "\n} while (a)", 1),
];

/// Where a statement stands.
const STATEMENT: &[Host] = &[host("", "", 0)];

/// Where a property stands: in an object the author broke, in one that is joined where it fits,
/// beside each kind of neighbour, and in what is read as an object and is a pattern.
const PROPERTY: &[Host] = &[
    host("x = {\n", "\n};", 1),
    host("x = {\n", ",\n};", 1),
    host("x = {\n", "\u{c},/* ccccccc */\nz\n};", 1),
    host("x = {\n", "\u{c}\n,/* ccccccc */\nz\n};", 1),
    host("x = {\n", ",\n\u{c}/* ccccccc */ // c\nz\n};", 1),
    host("x = {\n", ",\n\u{a0}/* ccccccc */ // c\nz\n};", 1),
    host("x = {\nz,\n", ",\nz: 1\n};", 1),
    host("x = { z,\n", ",\nz: 1 };", 1),
    host("x = { z: { z },\n", ",\n...z };", 1),
    host("x = { ", " };", 1),
    host("x = {\n'z-z': z < z,\n", ",\n\n1: z > (z),\n};", 1),
    host("z({\n", "\n});", 1),
    host("z({ z,\n", "\n}, z);", 1),
    host("z(z, {\n", ",\nz() {}\n});", 1),
    host("z.z().z().z(z, { z,\n", "\n}).z();", 2),
    host("z(() => ({\n", "\n}));", 1),
    host("return {\n", "\n};", 1),
    host("return {\nz,\n", ",\nz: 1\n};", 1),
    host("x = {\nz\n/* c */,\n", "\n};", 1),
    host("x = {\nz: (z\n/* c */),\n", "\n};", 1),
    host("x = ({ z }) => (z) => ({\n", "\n});", 1),
    host("x = (z): z => (z) => [{\n", "\n}, z];", 1),
    host("import('z', {\n/* c */ /* c */\n", ",\n/* c */\nz\n});", 1),
    host("x = <z>{\n/* c */ /* c */\n", ",\n/* c */\nz\n}.z;", 1),
    host(
        "import('z', {\n/* c */ /* c\n/* c */\n",
        ",\n/* c */\nz\n});",
        1,
    ),
    host("return [{\n", "\n}, { z }];", 2),
    host("return z && { z,\n", "\n};", 2),
    host("x = z ? {\n", "\n} : z;", 2),
    host("x = { zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz: {\n", "\n} };", 2),
    host("x = `${{\n", "\n}}`;", 1),
    host("({\n", "\n} = z);", 1),
    host("({ z,\n", "\n} += z);", 1),
    host("const {\n", ",\n} = z;", 1),
    host("z(({\n", "\n}) => z);", 1),
    host("z(async ({ z,\n", "\n}, z) => {});", 1),
    host("for ({\n", "\n} of z) z();", 1),
    host("class A { @z({\n", "\n}) z = { z }; }", 2),
    host("z({ // c\n", "\n});", 1),
    host("z(/* c */ {\n/* c */\n", "\n/* c */\n} /* c */);", 1),
    host("z\n// c\n.z({\n", "\n});", 2),
    // the object is in a flat region behind a blank line, and a group too wide for its line follows
    host(
        "x = z.z().z(z,\n\n{\n",
        "\n} as zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz<zzzzzzzzzzzzzzzzzzzzzzzzzzzz, zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz>);",
        1,
    ),
];

/// What stands ahead of a statement on its line.
const BEFORE: &[&str] = &[
    "/* cccccc */ ",
    "/* c */",
    "/* ccccccc */\u{a0}",
    "/* ccccccc */\u{c}",
    "/* ccccccc */\u{2028}",
    "/* ccccccc */\u{2028}\n",
    "/* ccccccc */\u{c}\n",
    "/* ccccccc */\n\u{2028}",
    "// c\u{2028}",
    "/* c\n*/ ",
    "a; ",
    "a /* ccccccc */; ",
    "e: a /* ccccccc */; ",
    "a /* ccccccc */;\n",
    "a; /* ccccccc */\n",
    ";",
    "// c\n",
    "// format-ignore\n",
    "b: ",
    "if (a) ",
    "{} ",
    "a\n",
    "do {} while (a) ",
];

/// What stands behind it.
const AFTER: &[&str] = &[
    " /* ccccccc */",
    "/* ccccccc */",
    "\n; /* ccccccc */",
    ";; /* ccccccc */",
    "\u{feff}/* ccccccc */",
    "\u{b}/* ccccccc */",
    "\t/* ccccccc */",
    "\u{2028}/* ccccccc */",
    "\n\u{2028}/* ccccccc */",
    "\u{2028}\n/* ccccccc */",
    " /* c\n*/",
    " // ccccccc",
    " a;",
    "\n/* c */",
    "\n\n\n// c",
];

/// Words that are names in one place and syntax in another.
const WORDS: &[&str] = &[
    "is",
    "as",
    "asserts",
    "satisfies",
    "keyof",
    "readonly",
    "unique",
    "infer",
    "of",
    "in",
    "out",
    "get",
    "set",
    "static",
    "accessor",
    "async",
    "await",
    "yield",
    "let",
    "type",
    "abstract",
    "declare",
    "namespace",
    "module",
    "global",
    "using",
    "from",
    "this",
    "super",
    "new",
    "void",
    "typeof",
    "delete",
    "instanceof",
    "const",
    "undefined",
    "null",
    "any",
    "string",
    "object",
    "import",
    "target",
    "meta",
    "assert",
    "with",
    "default",
    "require",
    "override",
    "extends",
    "export",
    "return",
    "case",
    "if",
    "class",
    "function",
    "enum",
    "true",
    "super",
    "throw",
];

const OPERATORS: &[&str] = &[
    " + ",
    " - ",
    " * ",
    " % ",
    " / ",
    " ** ",
    " && ",
    " || ",
    " ?? ",
    " === ",
    " == ",
    " < ",
    " > ",
    " | ",
    " & ",
    " ^ ",
    " << ",
    " >> ",
    " >>> ",
    " >= ",
    " in ",
    " instanceof ",
    " = ",
    " += ",
    " >>= ",
    " ||= ",
    " as ",
    " satisfies ",
    ", ",
    " is ",
    " => ",
    ": ",
    " ? ",
];

/// Put in at a token's edge.
const TAILS: &[&str] = &[
    "/* c */",
    " /* c */ ",
    "// c\n",
    "\n",
    "\t",
    "  ",
    ";",
    ",",
    "!",
    "?",
    "...",
    "-",
    "+",
    "~",
    "await ",
    "new ",
    "typeof ",
    "async ",
    "keyof ",
    "readonly ",
    "<A<B>>",
    "<A>",
    " + b",
    " && b",
    " || b % c",
    ".b",
    ".b()",
    ".c(d)",
    "[0]",
    "(x)",
    "(a)(b)",
    " as T",
    " satisfies T",
    " ? b : c",
    "?.d",
    "?.(e)",
    "?.[f]",
    "<T>()",
    "`x`",
    "++",
    "--",
    " = e",
    " = { a: 1 }",
    " => b",
    ": T",
    "()",
    "{}",
    "[]",
    " is B",
    " is[B]",
    ": (a) => a is B",
    "\u{a0}",
    "\u{2028}",
];

/// Put in between two tokens' edges.
const OPERANDS: &[&str] = &[
    "{ a }",
    "{ a: 1 }",
    "{ a: { b } }",
    "{ a = {} }",
    "{ a: [b] }",
    "[[1, 2], [3, 4]]",
    "[{ a: 1, b: 2 }, { a: 3, b: 4 }]",
    "[, a]",
    "[a, , b]",
    "(a) => b",
    "a => b",
    "() => {}",
    "(a) => (b) => c",
    "({ a }) => a",
    "({ a: { b } }) => a",
    "(a): a is B => c",
    "(a): asserts a => c",
    "/x/gi",
    "1.50",
    "0xAB",
    "0XaB",
    ".5",
    "5.",
    "1e5",
    "1E5",
    "1_000",
    "1n",
    "007",
    "'a'",
    "\"a\"",
    "'it\\'s'",
    "'\\d'",
    "'\t'",
    "'\t\t\t\t\t\t\t\t'",
    "`a${b}c`",
    "`a${ b }c`",
    "`\t\t\t\t`",
    "`a${`b${c}`}`",
    "'\u{4e2d}\u{6587}'",
    "a ? b : c",
    "a ? b : c ? d : e",
    "x.y.z().w()",
    "a().b().c()",
    "a.b().c().d()",
    "!(a && b)",
    "(a || b) && c",
    "a && b || c",
    "a % b * c",
    "a * b % c",
    "a ** -b",
    "(-a) ** b",
    "new A",
    "new A()",
    "new (a())()",
    "new (a.b().c)",
    "await b",
    "-1",
    "- 1",
    "a - -b",
    "a+b",
    "a < b",
    "a<b",
    "a<b>(c)",
    "<A<B>>a",
    "<A>b",
    "function () {}",
    "class {}",
    "async () => b",
    "...a",
    "{ 'a': 1 }",
    "{ 'a-b': 1 }",
    "{ 1: a }",
    "{ [a]: 1 }",
    "{ a() {} }",
    "{ get a() {} }",
    "x as const",
    "void 0",
    "this.#a",
    "#a in b",
    "(a, b)",
    "a = b",
    "(a = b)",
    "import('a')",
    "import.meta",
    "new.target",
    "\\u0061b",
    "a\\u{62}",
];

fn pick<'a>(rng: &mut Rng, from: &[&'a str]) -> &'a str {
    from[rng.below(from.len())]
}

/// One variation of `statement`, and how to read it.
fn vary(line: &str, slots: &[Host], rng: &mut Rng) -> (String, SourceReading) {
    let mut s = line.to_string();
    let slot = &slots[rng.below(slots.len())];
    for _ in 0..[0, 1, 1, 2][rng.below(4)] {
        mutate(&mut s, rng);
    }
    let template = rng.below(6) == 0;
    // the indent of the template's text, past what most code has
    let text_indent = if template { 1 + rng.below(60) } else { 0 };
    let hosts: Vec<&Host> = (0..[0, 0, 1, 1, 2, 3, 5, 8][rng.below(8)])
        .map(|_| &HOSTS[rng.below(HOSTS.len())])
        .collect();
    let levels = slot.levels
        + hosts.iter().map(|h| h.levels).sum::<usize>()
        + if template {
            text_indent.div_ceil(2) + 1
        } else {
            0
        };
    if rng.below(2) == 0 {
        let width = (PRINT_WIDTH + 6).saturating_sub(2 * levels + rng.below(14));
        pad(&mut s, width, rng);
    }
    if rng.below(5) == 0 {
        s.insert_str(0, pick(rng, BEFORE));
    }
    if rng.below(5) == 0 {
        s.push_str(pick(rng, AFTER));
    }
    for host in std::iter::once(&slot).chain(&hosts) {
        s = format!("{}{s}{}", host.open, host.close);
    }
    if template {
        let text = if rng.below(3) == 0 {
            "\t".repeat(text_indent.div_ceil(2))
        } else {
            " ".repeat(text_indent)
        };
        let tag = pick(rng, &["", "", "css", "a.b"]);
        let lead = pick(rng, &["", "", "a", "a ${b} ", "${`\n${b}`} ", "${b}\n"]);
        s = format!("x = {tag}`\n{text}{lead}${{foo(() => {{\n{s}\n}})}}`;");
    }
    match rng.below(12) {
        0 => (s, seed_reading("a.js")),
        1 => (
            format!("<script lang=\"ts\">\n{s}\n</script>\n"),
            ParserType::Svelte.into(),
        ),
        _ => (s, ParserType::TypeScript.into()),
    }
}

/// One variation of `lines`, a statement over several lines, and how to read it.
fn vary_lines(lines: &str, rng: &mut Rng) -> (String, SourceReading) {
    let mut lines: Vec<String> = lines.lines().map(str::to_string).collect();
    let hosts: Vec<&Host> = (0..[0, 0, 0, 1, 1, 2, 3, 6][rng.below(8)])
        .map(|_| &HOSTS[rng.below(HOSTS.len())])
        .collect();
    let levels = hosts.iter().map(|h| h.levels).sum::<usize>();
    for _ in 0..[0, 1, 1, 1, 2, 3][rng.below(6)] {
        vary_line(&mut lines, levels, rng);
    }
    let mut s = lines.join("\n");
    if rng.below(4) == 0 {
        mutate(&mut s, rng);
    }
    if rng.below(8) == 0 {
        s.insert_str(0, pick(rng, BEFORE));
    }
    if rng.below(8) == 0 {
        s.push_str(pick(rng, AFTER));
    }
    // as its host's statements stand, or as it was
    if rng.below(2) == 0 {
        let indent = "\t".repeat(if rng.below(4) == 0 {
            rng.below(5)
        } else {
            levels
        });
        s = s
            .split('\n')
            .map(|line| {
                if line.is_empty() {
                    String::new()
                } else {
                    format!("{indent}{line}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    for host in &hosts {
        s = format!("{}{s}{}", host.open, host.close);
    }
    match rng.below(12) {
        0 => (s, seed_reading("a.js")),
        1 => (
            format!("<script lang=\"ts\">\n{s}\n</script>\n"),
            ParserType::Svelte.into(),
        ),
        _ => (s, ParserType::TypeScript.into()),
    }
}

/// Change one line of `lines`, or the break past it.
fn vary_line(lines: &mut Vec<String>, levels: usize, rng: &mut Rng) {
    let at = rng.below(lines.len());
    let indent = lines[at].len() - lines[at].trim_start_matches('\t').len();
    let tabs = |n: usize| "\t".repeat(n);
    match rng.below(14) {
        0..=2 => {
            // to the print width, or a little to either side of it
            let mut text = lines[at][indent..].to_string();
            let width = (PRINT_WIDTH + 4).saturating_sub(2 * (levels + indent) + rng.below(9));
            pad(&mut text, width, rng);
            lines[at] = tabs(indent) + &text;
        }
        3 | 4 if at + 1 < lines.len() => {
            let next = lines.remove(at + 1);
            let gap = if rng.below(3) == 0 { "" } else { " " };
            lines[at] = format!("{}{gap}{}", lines[at], next.trim_start_matches('\t'));
        }
        5 | 6 => {
            let text = lines[at].clone();
            let cut = edge(&text, rng);
            lines[at] = text[..cut].trim_end_matches(' ').to_string();
            let rest = text[cut..].trim_start_matches(' ');
            let deeper = indent + rng.below(2);
            lines.insert(at + 1, tabs(deeper) + rest);
        }
        7 => lines.insert(at, String::new()),
        8 => {
            let comment = pick(
                rng,
                &[
                    "// c",
                    "/* c */",
                    "/** c */",
                    "/**\n * c\n */",
                    "/*\n c\n*/",
                    "// c ",
                    "//",
                ],
            );
            let indent = (indent + rng.below(3)).saturating_sub(1);
            for (i, line) in comment.split('\n').enumerate() {
                lines.insert(at + i, tabs(indent) + line);
            }
        }
        9 => lines[at].push_str(pick(
            rng,
            &[
                " // c", " /* c */", "// c", " ", ";", ",", " // c ", "  // c",
            ],
        )),
        10 => {
            if rng.below(2) == 0 {
                lines[at].insert(0, '\t');
            } else if indent > 0 {
                lines[at].remove(0);
            }
        }
        11 => {
            let copied = lines[at].clone();
            let to = rng.below(lines.len() + 1);
            lines.insert(to, copied);
        }
        12 => {
            lines.remove(at);
            if lines.is_empty() {
                lines.push("a;".to_string());
            }
        }
        _ => {
            let mut text = lines[at][indent..].to_string();
            if !text.is_empty() {
                mutate(&mut text, rng);
            }
            lines[at] = tabs(indent) + &text;
        }
    }
}

/// Statements over several lines, for what the proof reads of where one breaks.
const LINES: &[&str] = &[
    "a(() => {\n\tb;\n});",
    "a('b', async () => {\n\tawait c();\n\n\tif (d) return;\n});",
    "a(b, (c, d) => {\n\te;\n\tf(() => {\n\t\tg;\n\t});\n});",
    "a(b, function (c) {\n\treturn c;\n});",
    "a((b) => c, (d) => {\n\te;\n});",
    "a({ b }, {\n\tc\n});",
    "a([b], {\n\tc: d,\n\t...e,\n\tf\n});",
    "a(b, {\n\t'c-d': e,\n\tf: {\n\t\tg: h\n\t}\n});",
    "a({\n\tb: () => {\n\t\tc;\n\t},\n\td() {\n\t\te;\n\t},\n\tget f() {\n\t\treturn g;\n\t}\n});",
    "a.b(c).d(() => {\n\te;\n});",
    "a.b((c) => d).e((f) => {\n\tg;\n});",
    "a.b({ c }).d({\n\te: f\n});",
    "a(b).c({\n\td\n});",
    "a(b)({\n\tc\n});",
    "a.b.c(() => {\n\td;\n}).e;",
    "a.b(c)[d](() => {\n\te;\n});",
    "a(b(() => {\n\tc;\n}));",
    "a(() => ({\n\tb\n}));",
    "await a(b, {\n\tc\n});",
    "(await a)({\n\tb\n});",
    "void a(() => {\n\tb;\n});",
    "a = {\n\tb: c\n};",
    "a.b = () => {\n\tc;\n};",
    "a = b = {\n\tc\n};",
    "a = b || {\n\tc\n};",
    "a = [{\n\tb\n}];",
    "a = ({\n\tb\n});",
    "a = {\n\tb\n} as C;",
    "const a = {\n\tb: { c, d: 1 },\n\t[e]: f\n};",
    "const a = (b, { c }) => {\n\treturn b;\n};",
    "const a = async ({ b: { c } }) => {\n\td;\n};",
    "const a = (b) => (c) => {\n\td;\n};",
    "const a = function () {\n\tb;\n};",
    "const a = new B({\n\tc\n});",
    "const { a, b } = c({\n\td\n});",
    "const { a = 1, b = 2, c } = d(() => {\n\te;\n});",
    "const a: B<C, D> = {\n\te\n};",
    "const a = b<C>({\n\td\n});",
    "const a = {\n\tb\n}, c = d;",
    "export const a = {\n\tb\n};",
    "export default {\n\ta: b\n};",
    "export default function a() {\n\tb;\n}",
    "export function a(b: C, d = 1): E {\n\treturn f;\n}",
    "async function a({ b }: { b: C }) {\n\td;\n}",
    "function a() {\n\t/** b */\n\tc;\n\n\t// d\n\te; // f\n}",
    "if (a) {\n\tb;\n}",
    "if (a && b) {\n\tc;\n} else if (d) {\n\te;\n} else {\n\tf;\n}",
    "if (a) {\n\tb;\n} else {\n}",
    "if (a) {\n\tb;\n} else c;",
    "if (a) b;\nelse c;",
    "if (a) b;",
    "if (a) return;",
    "if (a(() => {\n\tb;\n})) {\n\tc;\n}",
    "for (const a of b) {\n\tc;\n}",
    "for (const a in b) {\n\tc;\n}",
    "for (let a = 0; a < b; a++) {\n\tc;\n}",
    "while (a) {\n\tb;\n}",
    "do {\n\ta;\n} while (b);",
    "try {\n\ta;\n} catch (b) {\n\tc;\n} finally {\n\td;\n}",
    "try {\n\ta;\n} catch {}",
    "switch (a) {\n\tcase b: {\n\t\tc;\n\t}\n}",
    "class A {\n\tb() {\n\t\tc;\n\t}\n}",
    "a: for (const b of c) {\n\td;\n}",
    "{\n\ta;\n}",
    "return {\n\ta,\n\tb: c\n};",
    "return a(b, () => {\n\tc;\n});",
    "return () => {\n\ta;\n};",
    "return function a() {\n\tb;\n};",
    "throw new A({\n\tb\n});",
    "({\n\ta\n}).b;",
    "x = a ? {\n\tb\n} : c;",
    "x = `${a(() => {\n\tb;\n})}`;",
    "import('a').then(({ b }) => {\n\tc;\n});",
    "a?.(() => {\n\tb;\n});",
    "a!.b(() => {\n\tc;\n});",
    "a.b().c().d(() => {\n\te;\n});",
    "type A = import('./bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', {\n\twith: { type: 'json' }\n});",
    "type A = import('./b', {\n\twith: { type: 'json', b: c }\n}) | C;",
    "type A = typeof import('./b', {\n\twith: { type: 'json', b: c }\n}) | C;",
    "type A = C extends b ? A : import('./b', {\n\twith: { type: 'json', b: c }\n}) extends C ? C : D;",
    "foo(x as import('./b', {\n\twith: { type: 'json', b: c }\n}) | C, b);",
    "type A = { [K in A as { [K in A as (({ z = () => {\nfoo('json', b);\n} }: G) => F) | D]: B } | A]: C };",
    "type A = { [K in A as { [K in A as { m({ z = () => {\nfoo('json', b);\n} }: G): F } | D]: B } | A]: C };",
    "type A = { [K in A as { [K in A as { new ({ z = () => {\nfoo('json', b);\n} }: G): F } | D]: B } | A]: C };",
    "type A = { [K in A as { [K in A as ((...[z = () => {\nfoo('json', b);\n}]: G) => F) | D]: B } | A]: C };",
];

/// Widen `s` to about `width` bytes, in a name or in a string.
fn pad(s: &mut String, width: usize, rng: &mut Rng) {
    let Some(missing) = width.checked_sub(s.len()).filter(|n| *n > 0) else {
        return;
    };
    let quote = s.find('\'').map(|at| at + 1);
    let name = s
        .rfind('.')
        .or_else(|| s.rfind(' '))
        .map(|at| at + 1)
        .filter(|at| s[*at..].starts_with(|c: char| c.is_ascii_alphabetic()));
    match (quote, name) {
        (Some(at), _) if name.is_none() || rng.below(3) == 0 => {
            let (tabs, wide) = (rng.below(4) == 0, rng.below(6) == 0);
            let fill = if tabs {
                "\t".repeat(missing / 2) + &"w".repeat(missing - 2 * (missing / 2))
            } else if wide {
                "\u{4e2d}".repeat(missing / 2)
            } else {
                "w".repeat(missing)
            };
            s.insert_str(at, &fill);
        }
        (_, Some(at)) => s.insert_str(at, &"w".repeat(missing)),
        _ => {}
    }
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii()
}

/// A place between two tokens, roughly.
fn edge(s: &str, rng: &mut Rng) -> usize {
    let bytes = s.as_bytes();
    for _ in 0..40 {
        let at = rng.below(bytes.len() + 1);
        if s.is_char_boundary(at)
            && (at == 0 || at == bytes.len() || !(is_word(bytes[at - 1]) && is_word(bytes[at])))
        {
            return at;
        }
    }
    0
}

fn two_edges(s: &str, rng: &mut Rng) -> (usize, usize) {
    let (a, b) = (edge(s, rng), edge(s, rng));
    (a.min(b), a.max(b))
}

/// Change `s` in one place.
fn mutate(s: &mut String, rng: &mut Rng) {
    /// One of the places `found` lists.
    fn one<T: Copy>(found: &[T], rng: &mut Rng) -> Option<T> {
        (!found.is_empty()).then(|| found[rng.below(found.len())])
    }
    match rng.below(14) {
        0 | 1 => {
            let spaces: Vec<usize> = s.match_indices(' ').map(|(at, _)| at).collect();
            if let Some(at) = one(&spaces, rng) {
                s.remove(at);
            }
        }
        2 => s.insert(edge(s, rng), ' '),
        3 | 4 => s.insert_str(edge(s, rng), pick(rng, TAILS)),
        5 => {
            let (a, b) = two_edges(s, rng);
            if a < b {
                s.insert(b, ')');
                s.insert(a, '(');
            }
        }
        6 | 7 => {
            let found: Vec<(usize, usize)> = OPERATORS
                .iter()
                .flat_map(|op| s.match_indices(op).map(|(at, _)| (at, op.len())))
                .collect();
            if let Some((at, len)) = one(&found, rng) {
                s.replace_range(at..at + len, pick(rng, OPERATORS));
            }
        }
        8 => s.insert_str(edge(s, rng), pick(rng, OPERANDS)),
        9 | 10 => {
            // a whole word, for a contextual one or an operand
            let bytes = s.as_bytes();
            let starts: Vec<usize> = (0..bytes.len())
                .filter(|&i| is_word(bytes[i]) && (i == 0 || !is_word(bytes[i - 1])))
                .collect();
            if let Some(at) = one(&starts, rng) {
                let end = bytes[at..]
                    .iter()
                    .position(|b| !is_word(*b))
                    .map_or(bytes.len(), |n| at + n);
                let list = if rng.below(2) == 0 { WORDS } else { OPERANDS };
                s.replace_range(at..end, pick(rng, list));
            }
        }
        11 => {
            let closers: Vec<usize> = s
                .match_indices([')', ']', '}', '>'])
                .map(|(at, _)| at)
                .collect();
            if let Some(at) = one(&closers, rng) {
                s.insert(at, ',');
            }
        }
        12 => {
            let (a, b) = two_edges(s, rng);
            s.replace_range(a..b, "");
        }
        _ => {
            let (a, b) = two_edges(s, rng);
            let copied = s[a..b].to_string();
            s.insert_str(edge(s, rng), &copied);
        }
    }
}

/// The source of a generated program: bodies nested in bodies, several statements to each.
fn program(own: &[&str], rng: &mut Rng) -> String {
    let mut out = String::new();
    body(own, rng, 0, &mut out);
    out
}

/// Where a generated body stands: what opens it and what closes it, up to the statement's end.
/// `$` is a generated expression, `@` a name that may be long.
const BODIES: &[(&str, &str)] = &[
    ("function f(a = $) {\n", "\n}"),
    ("if ($) {\n", "\n} else @();"),
    ("class A extends @ {\nb = $;\nm() {\n", "\n}\n}"),
    ("class A {\nb = () => {\n", "\n};\nstatic {\na = $;\n}\n}"),
    ("switch ($) {\ncase $:\n", "\n}"),
    ("for (let { x = () => {\n", "\n} } = $; ; ) {}"),
    ("for (let [x = function () {\n", "\n}] = $, y = $; ; ) {}"),
    ("for (let x = () => {\n", "\n}; ; ) {}"),
    ("for (const { x = () => {\n", "\n} } of $) {}"),
    ("for (x = $; $; x++) {\n", "\n}"),
    ("const { x = () => {\n", "\n} } = $;"),
    ("x = (a = {}) => (b) => ({ c() {\n", "\n} });"),
    ("x = (a = {}) => (b) => [class { c() {\n", "\n} }];"),
    ("const x = (a: T): U => (b) => () => {\n", "\n};"),
    ("x = (a) => (b) => foo(function () {\n", "\n}, $);"),
    ("x = foo(`\n        ${() => {\n", "\n}}`).@;"),
    ("const x = foo(`\n${$} ${() => {\n", "\n}}`)!.@;"),
    ("x = foo($, () => {\n", "\n}).@;"),
    ("const x = foo(() => {\n", "\n}, $).@.b($).c($);"),
    ("x = @(() => {\n", "\n}) || $;"),
    ("x = $ ? () => {\n", "\n} : $;"),
    ("x = new @({ a: $, b() {\n", "\n} });"),
    ("x[(() => {\n", "\n})()].@ = $;"),
    ("x = { a: $, get b() {\n", "\n}, c: $ };"),
    ("foo(@, [() => {\n", "\n}, $]);"),
    ("return async () => {\n", "\n};"),
    ("try {\n", "\n} finally {\na = $;\n}"),
    ("@decorator(() => {\n", "\n})\nclass A {}"),
    ("enum A { a = (() => {\n", "\n})() }"),
    ("type A = ({ [() => {\n", "\n}]: a } | b)[] | c;"),
    ("a<b, c><d>(() => {\n", "\n});\na = b<c><() => d>a;"),
    ("x = <T>(() => {\n", "\n});"),
    ("x = (() => {\n", "\n}) as T;"),
    ("do {\n", "\n} while ($)"),
    ("a: {\n", "\n}"),
    // indents the parser's depth count holds no level for
    ("x = @.b().c().d(() => {\n", "\n}, $);"),
    (
        "x = a.b().c().d(e.f().g().h(i.j().k().l(() => {\n",
        "\n}, $), $), $);",
    ),
    ("x = a.b().c()[d.e().f()[(() => {\n", "\n})()]].g().h();"),
    ("x = a ? b : c ? { d: e ? () => {\n", "\n} : $ } : $;"),
    ("x = a ? b.c().d().e({ f() {\n", "\n} }, $) : $;"),
    ("return @(() => {\n", "\n}, $, () => $) || $;"),
    ("return [() => {\n", "\n}, $] in $;"),
    ("throw (@.b(() => {\n", "\n}, $), $);"),
    ("return function () {\n", "\n} ? $ : $;"),
    ("if (a.b().c().d(() => {\n", "\n}, $)) $;"),
    ("while (@.b().c().d($, () => {\n", "\n})) @();"),
    ("switch (@(() => {\n", "\n}, $)) { case $: }"),
    ("for (const a of a.b().c().d(() => {\n", "\n}, $)) @();"),
    ("for (const a in a.b().c().d(() => {\n", "\n}, $)) @();"),
    ("do $; while (a.b().c().d(() => {\n", "\n}, $));"),
    ("for (; @($, () => {\n", "\n}); ) @();"),
    ("const a = @(() => {\n", "\n}, $), b = $;"),
    ("const a = $, b = @(() => {\n", "\n}, $);"),
    ("class A extends @($, () => {\n", "\n}) {}"),
    ("class A { @ = @($, () => {\n", "\n}) || $; }"),
    ("class A { static {\n", "\n} }"),
    ("x = class { @() {\n", "\n} }.b().c().d();"),
    ("x = { @: @($, () => {\n", "\n}) };"),
    ("x = { @: $ && @(() => {\n", "\n}) };"),
    ("x = { ...@($, { get a() {\n", "\n} }) };"),
    ("switch (a) { case b: {\n", "\n} default: $; }"),
    ("if (a) b(); else if ($) {\n", "\n} else c();"),
    ("x = (a = () => {\n", "\n}) => $;"),
    (
        "x = llllllllllllllllllllllllllllllllllllllllllll && llllllllllllllllllllllllllllllllllllllllllll ? $ : function () {\n",
        "\n} ? $ : $;",
    ),
    (
        "const a = llllllllllllllllllllllllllllllllllllllllllll && llllllllllllllllllllllllllllllllllllllllllll ? () => {\n",
        "\n} : $, b = $;",
    ),
    (
        "const a = $, b = llllllllllllllllllllllllllllllllllllllllllll && llllllllllllllllllllllllllllllllllllllllllll ? () => {\n",
        "\n} : $;",
    ),
    (
        "class llllllllllllllllllllllllllllllllllllllllllll extends g([() => {\n",
        "\n}], $) implements llllllllllllllllllllllllllllllllllllllllllll {}",
    ),
    ("return a.b().c().d(() => {\n", "\n}, $), $;"),
    // and those of a head with a comment in it
    ("() =>\n// c\n{\n", "\n};"),
    ("if (a) b; else\n// c\nif ($) {\n", "\n}"),
    ("function // c\na() {\n", "\n}"),
    ("class // c\na { b() {\n", "\n} }"),
    ("enum // c\na { b = (() => {\n", "\n})() }"),
    ("enum a { b =\n// c\n(() => {\n", "\n})() }"),
    ("for (// c\nconst a of @(() => {\n", "\n})) @();"),
    ("for (const a of () => {\n", "\n} // c\n) @();"),
    ("switch ($) { case\n// c\n() => {\n", "\n}: $; }"),
    ("x = @ // c\n(a ? () => {\n", "\n} : $, $);"),
    ("x = new\n// c\na(\n// c\n() => {\n", "\n});"),
    ("return a\n// c\n[() => {\n", "\n}];"),
    ("return (a ? () => {\n", "\n} : b)\n// c\n.c();"),
    ("const /* c */ a = $ % $ ? () => {\n", "\n} : $;"),
    ("throw (\na\n// c\n.b // c\n(() => {\n", "\n}));"),
    ("x = { /* c */ a: $, b() {\n", "\n}, // c\nc: $ };"),
    (
        "class A { /** c */ a = $; /** c */ b() {\n",
        "\n} /* c */ }",
    ),
    ("@($, /* c */ () => {\n", "\n} /* c */, $);"),
];

/// The same, for bodies only a module's or a namespace's own list holds.
const TOP_BODIES: &[(&str, &str)] = &[
    ("export default () => {\n", "\n};"),
    ("export const @ = () => {\n", "\n};"),
    ("namespace A.B {\n", "\n}"),
];

fn body(own: &[&str], rng: &mut Rng, depth: usize, out: &mut String) {
    for i in 0..=rng.below(3) {
        if i > 0 {
            out.push_str(pick(
                rng,
                &["\n", "\n", "\n", "\n\n", " ", "\n// c\n", "\n/* c */ "],
            ));
        }
        if depth < 6 && rng.below(3) != 0 {
            let (open, close) = if depth == 0 && rng.below(8) == 0 {
                TOP_BODIES[rng.below(TOP_BODIES.len())]
            } else {
                BODIES[rng.below(BODIES.len())]
            };
            fill(open, rng, out);
            body(own, rng, depth + 1, out);
            fill(close, rng, out);
        } else if let Some(line) = (!own.is_empty() && rng.below(3) == 0)
            .then(|| pick(rng, own))
            .filter(|line| depth == 0 || !line.starts_with(['i', 'e']))
            .filter(|line| tsv_ts::__private::parse(line).is_ok())
        {
            out.push_str(line);
        } else {
            let kind = pick(
                rng,
                &[
                    "$;",
                    "$;",
                    "$;",
                    "@ = $;",
                    "const @ = $;",
                    "let @: % = $;",
                    "return $;",
                    "@.@ += $;",
                    "type A = %;",
                    "@<%>($);",
                    "throw $;",
                    "const { a, @ } = $;",
                ],
            );
            fill(kind, rng, out);
        }
    }
}

/// What `write` writes, tried until it parses: one operand out of place would cost the whole
/// program. Empty if none of a few did.
fn parsing(mut write: impl FnMut(&mut String)) -> String {
    for _ in 0..6 {
        let mut text = String::new();
        write(&mut text);
        if tsv_ts::__private::parse(&text).is_ok() {
            return text;
        }
    }
    String::new()
}

/// Write `text` with a generated expression for each `$`, type for each `%` and name for each
/// `@` ahead of a name's place.
fn fill(text: &str, rng: &mut Rng, out: &mut String) {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            // `${` is a template's own, and `@d` a decorator's
            '$' if chars.peek() != Some(&'{') => {
                let value = parsing(|text| {
                    text.push_str("x = ");
                    expression(rng, 0, text);
                });
                out.push_str(value.get(4..).unwrap_or("a"));
            }
            '@' if chars.peek().is_none_or(|next| !next.is_ascii_lowercase()) => name(rng, out),
            '%' => type_text(rng, 0, out),
            c => out.push(c),
        }
    }
}

fn name(rng: &mut Rng, out: &mut String) {
    out.push_str(pick(
        rng,
        &[
            "a", "b", "foo", "x1", "of", "type", "get", "async", "$", "_b",
        ],
    ));
    let long = match rng.below(12) {
        0 => 20 + rng.below(75),
        1..=3 => 4 + rng.below(16),
        _ => 0,
    };
    out.extend(std::iter::repeat_n('w', long));
}

/// A list of up to `most` of what `item` writes.
fn list(rng: &mut Rng, out: &mut String, most: usize, mut item: impl FnMut(&mut Rng, &mut String)) {
    for i in 0..rng.below(most + 1) {
        if i > 0 {
            out.push_str(", ");
        }
        item(rng, out);
    }
}

fn expression(rng: &mut Rng, depth: usize, out: &mut String) {
    let next = depth + 1;
    if depth > 3 {
        return name(rng, out);
    }
    match rng.below(20) {
        0..=2 => name(rng, out),
        3 => out.push_str(pick(
            rng,
            &[
                "1", "'a'", "'b c'", "null", "this", "true", "[]", "{}", "`a`", "10",
            ],
        )),
        // a chain, whose layout counts its links and what they hold
        4..=8 => {
            name(rng, out);
            for _ in 0..=rng.below(5) {
                match rng.below(8) {
                    0..=2 => {
                        out.push_str(pick(rng, &[".", ".", ".", "?."]));
                        name(rng, out);
                    }
                    3 => {
                        out.push('[');
                        expression(rng, next, out);
                        out.push(']');
                    }
                    4 => {
                        out.push('<');
                        type_text(rng, 2, out);
                        out.push_str(">(");
                        list(rng, out, 2, |rng, out| expression(rng, next, out));
                        out.push(')');
                    }
                    5 => out.push_str(pick(rng, &["!", "`a`", "", ""])),
                    _ => {
                        out.push('(');
                        list(rng, out, 3, |rng, out| expression(rng, next, out));
                        out.push(')');
                    }
                }
            }
        }
        9..=11 => {
            expression(rng, next, out);
            out.push_str(pick(
                rng,
                &[
                    " + ",
                    " - ",
                    " * ",
                    " % ",
                    " && ",
                    " || ",
                    " ?? ",
                    " === ",
                    " < ",
                    " > ",
                    " | ",
                    " << ",
                    " in ",
                    " instanceof ",
                    " ** ",
                ],
            ));
            expression(rng, next, out);
        }
        12 => {
            out.push_str(pick(
                rng,
                &[
                    "!", "-", "+", "~", "typeof ", "void ", "await ", "new ", "++",
                ],
            ));
            expression(rng, next, out);
        }
        13 => {
            out.push_str(pick(
                rng,
                &[
                    "() => ",
                    "(a) => ",
                    "(a, b) => ",
                    "({ a }) => ",
                    "async (a) => ",
                ],
            ));
            expression(rng, next, out);
        }
        14 => {
            out.push('(');
            expression(rng, next, out);
            out.push(')');
        }
        15 => {
            out.push('[');
            list(rng, out, 3, |rng, out| expression(rng, next, out));
            out.push(']');
        }
        16 => {
            out.push_str("{ ");
            name(rng, out);
            out.push_str(pick(rng, &[": ", ", ...", ", b: "]));
            expression(rng, next, out);
            out.push_str(" }");
        }
        17 => {
            expression(rng, next, out);
            out.push_str(" ? ");
            expression(rng, next, out);
            out.push_str(" : ");
            expression(rng, next, out);
        }
        18 => {
            expression(rng, next, out);
            out.push_str(pick(rng, &[" as ", " satisfies "]));
            type_text(rng, 2, out);
        }
        _ => {
            out.push_str("`a${");
            expression(rng, next, out);
            out.push_str("}b`");
        }
    }
}

fn type_text(rng: &mut Rng, depth: usize, out: &mut String) {
    let next = depth + 1;
    if depth > 3 {
        return name(rng, out);
    }
    match rng.below(10) {
        0..=3 => out.push_str(pick(
            rng,
            &["A", "string", "void", "A.B", "'a'", "1", "this", "null"],
        )),
        4 => {
            type_text(rng, next, out);
            out.push_str(pick(rng, &["[]", "[A]", " | B", " & B"]));
        }
        5 => {
            name(rng, out);
            out.push('<');
            type_text(rng, next, out);
            out.push('>');
        }
        6 => {
            out.push_str(pick(
                rng,
                &["() => ", "(a: A) => ", "new () => ", "(a) => a is "],
            ));
            type_text(rng, next, out);
        }
        7 => {
            out.push('[');
            list(rng, out, 3, |rng, out| type_text(rng, next, out));
            out.push(']');
        }
        8 => {
            out.push_str(pick(rng, &["keyof ", "readonly ", "typeof a.b | "]));
            type_text(rng, next, out);
        }
        _ => {
            out.push('(');
            type_text(rng, next, out);
            out.push(')');
        }
    }
}
