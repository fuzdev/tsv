# Performance

Profiling tools and tracking for the TypeScript/Svelte/CSS formatter (the measurement method: [performance_method.md](./performance_method.md)).

**Goal:** Identify where time is spent, make targeted improvements, and measure before/after.

## Formatter Pipeline

```
source → Parse → AST → Format → formatted string
         lexer    │      whole program:
         parser   │        build_program_doc() → DocId (arena-allocated)
                  │        write_arena_doc() → arena_print_doc_with_indent_resolved_into()
                  │          └── arena_fits() (line-breaking decisions)
                  │
              tsv_ts::__private::parse()           tsv_ts::__private::format_ast()
```

TypeScript builds the whole program's doc as arena-allocated `DocId` nodes and renders it once (CSS renders per declaration, Svelte per root node). This means the cleanest measurable phase split is **parse vs format**. Within format, `perf` can break down time further by function.

**Key files:**

- Parse — `tsv_ts` — `parser::parse_typescript()`
- Format (orchestration) — `tsv_ts` — `printer::Printer::print_program()`
- Doc building — `tsv_ts` — `printer::Printer::build_statement_doc()` → `DocId`
- Doc rendering — `tsv_lang` — `doc::arena_render::arena_print_doc_with_indent_resolved_into()`
- Line-break decisions — `tsv_lang` — `doc::arena_fits::arena_fits()`

## Measurement corpora

Comment- and allocation-path work is corpus-sensitive — comment density alone
varies by an order of magnitude across the trees below — so pick the corpus to
match what you're measuring, and **run a SmallVec-sizing histogram and the
heaptrack that validates it on the _same_ corpus.** Gate on the measured
alloc/wall delta, never a static spill rate: a high spill *rate* over a small
*population* (comment-collect spills are a fraction of a percent of all
allocations) is a negligible absolute change.

Every corpus below is a collection of the `../corpora` snapshot (`fuzdev/corpora`), so
a profile names one pinned commit and two sessions measure the same bytes; the live
working trees of the same repos (`../zzz/src/lib`, …) work too, but drift.

- **Headline rate / profile** — `../corpora/collections/zzz/src/lib`. Typical app code,
  comment-sparse; the per-byte baseline the tables here track.
- **Comment- / alloc-dense stress** — `../corpora/collections/fuz_app/src/lib`. TSDoc-dense
  library code; the extreme for comment-path and allocation changes (zzz's
  comment density is a fraction of fuz_app's, so zzz alone under-represents
  these paths).
- **Svelte-component-dense** — `../corpora/collections/fuz_ui/src/lib`. Mostly `.svelte`
  components with a thin `.ts` slice — the markup-heavy complement to
  fuz_app's TSDoc-dense TS, and a stable in-ecosystem stand-in for the
  external `.svelte` slices below.
- **Representative real-world** — `../corpora/collections/svelte/packages/svelte/src`,
  `../corpora/collections/kit/packages/kit/src`, and
  `../corpora/collections/svelte-docinfo/src`. Large, diverse
  sources at moderate comment density — the middle ground the two app corpora
  bracket. svelte and kit are mostly `.js`, which
  tsv formats like the rest of the JS/TS family (parsed as TypeScript), so all
  three sources are formattable end to end.

**Measuring one language in isolation:** because `profile`/`json_profile` route
every non-`.svelte`/`.css` file to the TypeScript parser, a directory that
co-locates other files with the language under test pollutes that language's
rate — e.g. `../prettier/tests/format/css` holds per-directory `.js` test
drivers beside its `.css` fixtures. Copy only the target extension into a
scratch directory and profile that.

**There is no CSS corpus in the list above, and the obvious guess is a trap.**
`../corpora/collections/fuz_css/src` is a CSS *framework*, but by bytes it is ~92% TypeScript —
profiling it measures the TS path and reads a CSS change as noise, which is
exactly how a real CSS win gets mistaken for a placement artifact (and a CSS
*regression* gets missed).

**Build a genuine `.css`-only corpus, from authored CSS, in four steps.** This is
the recipe that produced the ~1.1 MB / 638-file corpus the CSS numbers below are
taken on — enough to hold a sub-percent read steady:

1. **Extract every `<style>` body from a `.svelte` corpus.** This is where the
   ecosystem's CSS actually lives, and the size is itself worth knowing: 1,695
   components yield **560 blocks totalling only 265 KB**, so real app CSS is a
   small fraction even of a Svelte repo. (Skip a body containing `${` — that is a
   `<style>` inside a JS template literal, not CSS.)
2. **Add every standalone `.css` that `tsv format --list` finds** across the
   ecosystem repos — the product's own gitignore-aware scope rule, never a bare
   `find`, which pulls in minified build bundles.
3. **Add `benches/js/.cache/svelte_styles/`** (`npm run
   bench:harvest:svelte-styles`), the `.svelte` `<style>` blocks of the perf view's
   (third-party) collections, concatenated one file per collection.
4. **Add vendored-but-authored stylesheets** — icon fonts, map widgets,
   `fuz_css/dist/{theme,style}.css`.

⚠️ **Three exclusions, each of which measurably distorts the result.**
**(a) `*.min.css`**: a minified bundle is comment-free and newline-free, so one
file can dominate a 1 MB corpus and re-weight every share on the board — the same
mechanism by which a handful of hashed SvelteKit bundles once made a lever read
four times too small. **(b) The spec and test checkouts** (`../csswg-drafts`,
`../wpt`): `../wpt` alone contributes ~390 files of CSS test data, and it is the
*same* data as the `wpt_css` grading cache, so a board built from it double-counts
the corpus the change is graded against. **(c) `tests/` inside this repo**, which
holds encoding and charset fixture data rather than authored CSS.

`benches/js/.cache/wpt_css` remains the right corpus for **grammar breadth and
byte-identity sweeps** — 22,310 files — but not for a board: at a 246-byte median
it measures per-file setup rather than the printer.

For attribution in the other direction, a **pure-`.ts`** corpus (no `.svelte` — a
`.svelte` file's `<style>` block routes through the CSS parser) is the control
that must read ~0.000% for a CSS-only change.

## Tooling

The tools, in order of use:

### 1. `tsv_debug profile` — phase timing

Measures parse vs format timing across files. Pure Rust, no external dependencies.
The `--bind` form instead measures parse vs lower+bind timing through the
`tsv_check` crate (the experimental typechecker, which may never ship — see
[typechecker.md](typechecker.md); TypeScript files only) and reports peak RSS
(`VmHWM` from `/proc/self/status`) — the binder's standing perf-anchor form;
add `--flow-stats` for its deterministic flow-construction counters. The
`--strip` form times `tsv_ts::strip` over what a module loader strips (`.ts` /
`.mts` / `.cts`, no declaration file): the strip parses inside, so its second
column is the strip's time less the parse's — the walk and the blanking copy —
and `total` is the whole strip.

Each parse takes fresh stores by default, so a document pays its stores' first
allocation and growth. `--warm` (format mode) instead parses into stores kept warm
across files and iterations — each language's `WarmStores`, taken and parked outside
the timed regions — the stores' lifecycle in `tsv format`'s `Formatter`, the public
free functions and every binding. A board of what ships takes `--warm`; a row the
default form shows in allocation or store growth may be one the product never pays.

By default each file runs its iterations back to back. `--sweep` instead runs every file
once a round, rounds outer — what a batch format or a bench row does. The repeat loop
leaves the branch predictors and caches trained on the file it just ran, so it reads
every phase low, parse most, and Svelte and CSS more than TypeScript: a relative A/B on
one tool may take either order, but an absolute time set beside another tool's sweep (or
a bench row) must come from `--sweep`. `json_profile` takes the same switch.

```bash
# Profile a directory
cargo run --release -p tsv_debug -- profile ../corpora/collections/zzz/src/lib

# Profile specific files
cargo run --release -p tsv_debug -- profile file1.ts file2.svelte

# More iterations for stability (default: 10)
cargo run --release -p tsv_debug -- profile ../corpora/collections/zzz/src/lib --iterations 20

# JSON output for scripting
cargo run --release -p tsv_debug -- profile ../corpora/collections/zzz/src/lib --json
```

Output shows per-file and aggregate timing, plus normalized rates. The
`split` column is parse time as a percentage of total (lower =
format-dominated, higher = parse-dominated); `us/KB` is the per-byte rate.
The summary block adds per-language totals (when languages are mixed) and
`per file` / `per KB` rows. Wall totals move with corpus growth/shrink, so
compare the rates across runs — on a quiet machine; rates normalize corpus
changes, not machine state (see the wall-clock caveat below):

```
                                   file    lang     size       parse      format       total  split    us/KB
                                   ----    ----     ----       -----      ------       -----  -----    -----
 .../src/lib/CapabilityWebsocket.svelte  svelte   12.3KB       608us     10.22ms     10.83ms     6%    876.9
  .../src/lib/SocketMessageQueue.svelte  svelte   10.1KB       502us      7.21ms      7.71ms     7%    763.1
          .../src/lib/socket_helpers.ts      ts     248B         6us         8us        14us    44%     57.7
                                                    ----       -----      ------       -----
                             (89 files)      ts  369.9KB     12.81ms     31.89ms     44.70ms    29%    120.8
                            (123 files)  svelte  250.1KB     11.67ms     70.81ms     82.49ms    14%    329.8
                            (212 files)          620.0KB     24.48ms    102.70ms    127.18ms    19%    205.1
                               per file            2.9KB       115us       484us       600us
                                 per KB                       39.5us     165.6us     205.1us

iterations: 30 (median shown)
```

The table above is illustrative sample output — absolute wall times are
machine-dependent; compare per-byte rates across runs, not wall totals. Uses
median of N iterations to reduce noise from OS scheduling.
The same aggregates (including the per-language breakdown under `langs`) are in
the `--json` output as `*_us_per_kb` / `*_us_per_file` fields.

To split the `format` column into doc build and render, build with the render
timers compiled in:

```bash
cargo run --profile corpus -p tsv_debug --features _internal_phase_timing -- profile ../corpora/collections/zzz/src/lib
```

This adds a per-language phase table (and `doc_build_us` / `render_us` in `--json`).
The render is the time inside the doc renderer's output entry points, and the doc
build is the rest of the format. The timers sit inside the `format` column, so don't
compare that column against a default build. They are a visible share of a CSS
format, which renders per declaration, so read the CSS split as a rough one.

### 2. `tsv_debug json_profile` — parse→wire emission timing

Times the two phases of the span-only JSON parse path (`parse` +
`convert_ast_json_bytes`, the wire `tsv parse` and the C FFI emit) per file across a
corpus; `--locations` times the Rust `loc` emitter
(`convert_ast_json_bytes_with_locations`, what `tsv parse --locations` writes) instead, and
`--tape` the wire writer's tape copy (`__private::write_tape` and the sink's `finish_words`,
over one sink kept across files) — what every binding's tape parse runs, and so the parse
product the npm packages ship; the binding's hand-over to its host and the JS decode are not
timed. Each writer walks the internal AST once and emits its wire directly, so there are no
sub-steps to decompose
(per-language pipeline shapes:
[architecture.md §Closed Scope, Open Convention](./architecture.md#closed-scope-open-convention)).
Pure Rust, no external dependencies.

```bash
# Profile a directory (aggregate report per language)
cargo run --release -p tsv_debug -- json_profile ../corpora/collections/zzz/src/lib

# JSON output with per-file data (e.g. to split costs by multibyte flag)
cargo run --release -p tsv_debug -- json_profile ../corpora/collections/zzz/src/lib --json
# Also: --iterations <n> (default: 5), --locations (the loc emitter), --tape (the tape copy),
# --warm (stores kept warm across files and iterations, as every binding keeps them),
# --sweep (every file once a round, rounds outer — see `profile` above)
```

Output shows, per language: file/byte/wire-byte/multibyte counts and the
`parse` and `write` medians (sums of per-file medians). `--json` also names the writer
it timed, `"wire": "span"` or `"loc"`, so two saved runs can't be diffed across writers
by accident.

**When A/B-ing a write-path change, read `write` from here and `parse` from
`profile` (§1) — not from this command.** Both phases run in one process against
one allocator, so a change that alters what the writer allocates also changes the
state the *next* iteration's `parse` starts from; that alone can move this
command's `parse` median by a few percent in either direction while the parse
code is untouched. `profile` (§1) never calls `convert_ast_json_bytes` at all,
which makes it both the trustworthy parse surface and the **null control** for a
write-path change: a genuine write-path win leaves its totals flat.

### 3. `[profile.profiling]` — cargo profile for perf

The release profile strips debug symbols (`strip = true`), making `perf` useless. The `profiling` profile keeps symbols at release speed:

```toml
# Already configured in Cargo.toml
[profile.profiling]
inherits = "release"
debug = true
strip = false
```

Build with: `cargo build --profile profiling -p tsv_debug`

Because `profiling` inherits `release` (only `debug`/`strip` differ), codegen
is identical — wall rates and `perf stat` instruction counts read the same on
either build; only the symbol-attributing tools (`perf report`/`annotate`,
heaptrack) need the `profiling` build's retained symbols.

### 4. `perf` — function-level and line-level hotspots

Once phase timing identifies _which_ phase to optimize, `perf` identifies _which functions_ within that phase.

```bash
# Record samples while profiling a workload
cargo build --profile profiling -p tsv_debug
perf record --call-graph=dwarf -- target/profiling/tsv_debug profile ../corpora/collections/zzz/src/lib

# Function-level hotspots (text output)
perf report --stdio

# Line-level hotspots within a specific function (its exact name as perf report prints it)
perf annotate --stdio -s '<the symbol, exactly as perf report prints it>'

# Collapsed stacks (greppable text, one line per unique stack; cargo install inferno)
perf script | inferno-collapse-perf > stacks.txt
grep fits_with_lookahead stacks.txt | head
```

`perf annotate -s` matches the **exact name** as shown in `perf report` — a
substring silently annotates nothing. The toolchain mangles symbols v0, which
a `perf` without a v0 demangler prints raw, crate disambiguators and all (the
example above): take the name from `perf report` (`grep` it for the
function's own name), never type it. A v0 name carries a monomorphization's
generic arguments, so each instance of `render_doc_core` (one per
`RenderPolicy`) is its own symbol. When `-s` still comes up empty, dump
everything and search by source line instead:

```bash
perf annotate --stdio > annotate.txt   # then search for the fn's source lines
```

⚠️ **`annotate` has two more silent-empty modes, and neither says why.** A
recording made with `--call-graph=dwarf` annotates empty — record *without* it
when the goal is line-level attribution (keep the dwarf recording separately for
callchain work). And `-s <exact name>` can still return nothing where an
unfiltered dump annotates that same symbol fine. **When `-s` is empty, dump
everything before concluding anything about the symbol** — an empty `-s` is
evidence about `perf`, not about the binary:

```bash
perf record -q -F 4000 -o flat.data -- <workload>       # no --call-graph
perf annotate -i flat.data --stdio > annotate.txt       # then slice the symbol out
```

`perf annotate` may segfault after writing usable output; the already-written
portion is still valid, so redirect to a file rather than piping to a reader.

⭐ **For "which lines of THIS function are hot", prefer `perf report` over
`annotate` entirely.** It answers in source lines rather than instruction
addresses, needs no multi-megabyte dump and no slicing, and does not crash:

```bash
perf report --stdio -q -g none \
  --symbols='<the symbol, exactly as perf report prints it>' --sort=srcline
#   one row per source line: children%, self%, file:line
```

⚠️ The line numbers are from one build and go stale on the next edit — read the
*shape* (which source construct dominates), not the digits, and re-take it against your own
binary. The two columns are children% and self%.

⭐⭐ **When the top source line is a big `match`, go one instrument further down — to
`objdump`.** A srcline board cannot tell four instructions from fourteen, so a dispatch line
that reads "the jump table, nothing to do here" may be carrying real work. Get that line's
instruction pointers out of `perf script` and disassemble around them:

```bash
perf script -i flat.data -F ip,sym,srcline \
  | awk '/<symbol>/{ip=$1; getline; if ($0 ~ /<file>.rs:<line>/) print ip}' \
  | sort | uniq -c | sort -rn        # the line's hot IPs (srcline prints on its own line)
nm -C --print-size target/profiling/tsv_debug | grep '<symbol>'   # the symbol's file vaddr
objdump -d --start-address=0x… --stop-address=0x… target/profiling/tsv_debug
```

The runtime IPs are PIE-relocated, so match them to the file by their low 12 bits (page offset
is preserved by `mmap`) and confirm by the block's shape. **The whole basic block's sample total
is sound, and it is an EV model**: block share ÷ instructions in the block = what one removed
instruction is worth, computable before any code is written.

⚠️ **Do not read the distribution *within* a basic block as instruction counts.** Straight-line
instructions that execute the same number of times routinely draw wildly different sample counts
— that is skid clustering after a long-latency operation, not work. Read the block total.

Reach for `annotate` when the question is genuinely *per-instruction* — which
store, which compare — and for that, cross-check it against this view: the two
agreeing is what rules out a symbol-resolution artifact. `--sort=srcline` alone
(no `--symbols`) ranks source lines across the whole profile.

**A name on the board is not necessarily a function.** With debug info present,
`perf` attributes samples to *inlined* frames too, so a symbol can top the report
while having no out-of-line copy anywhere in the binary — its cost is the work of
one source site, scattered across every caller. `perf annotate -s` returning
nothing is the tell; `nm` is the confirmation:

```bash
nm -C target/release/tsv_debug | grep node_header_impl   # empty ⇒ fully inlined
```

This changes what a fix can even look like: an inline-attributed leaf's cost is
one source site's work scattered across its callers — a "take that function
apart" lead is unbuildable as stated. Source-line attribution says what the cost
actually is (the worked case — the wire writer's per-node header, whose 16%
share turned out to be `Vec` append bookkeeping — continues in
[performance_method.md §An `inline(never)` leaf's real cost is paid by its caller](./performance_method.md#an-inlinenever-leafs-real-cost-is-paid-by-its-caller):

```bash
perf report --stdio --no-children -q -s srcline -g none   # flat, by source line
perf report --stdio --no-children -q -s srcfile,srcline   # + per-line callchains
```

⚠️ **An inlining verdict is a fact about one build, and it expires.** That same
leaf is out-of-line a few commits later, with `perf annotate` working on it
directly — nothing about it changed, the surrounding code did. Inlining, symbol
presence and monomorphization counts are all emergent from whole-program codegen,
so **re-run `nm` against the binary in front of you** rather than trusting a
recorded finding. The method is durable; the finding is not.

⚠️ Only **basenames** are printed, so std's `alloc/src/vec/mod.rs` and a crate's
own `mod.rs` are indistinguishable in the flat view — read a line's callchain
(drop `-g none`) to tell them apart.

⚠️ Board **shares** move when only the denominator does. That same leaf rose
15.97% → 16.63% across a change that made *other* things faster and left it
untouched. Compare absolute instruction or cycle counts across boards, never
percentages.

**Telling real work from a code-layout artifact — `perf stat`.** When a logically
tiny change moves the native wall, count instructions before chasing a function:
**instruction count is layout-independent** (code placement cannot change how many
instructions run), so it separates real added work from a frontend/i-cache effect.

```bash
# Deterministic counts (±0.00% across -r runs); compare two binaries, one workload
perf stat -r 4 -e instructions,cycles,branches,branch-misses \
  target/profiling/tsv_debug profile ../corpora/collections/fuz_app/src/lib --iterations 30
```

A near-flat instruction delta (e.g. ≤0.1%) paired with a larger cycles delta and a
drop in instructions-per-cycle is usually read as a code-placement artifact — added
code (a new monomorphization, more inlining) shifting hot functions across cache
lines. That reading is often right, and **this recipe cannot establish it**: it
compares one binary against one binary, and a build's code layout is worth
~1.2–1.8% of cycles on its own ([performance_method.md §Reading `cycles:u`](./performance_method.md#reading-cyclesu-the-offset-belongs-to-the-binary-and-it-is-code-layout)). Below that, the recipe
reports a layout draw whichever way it comes out — a candidate that reads +1.2%
cycles at flat instructions and a *baseline rebuilt against itself* are the same
measurement. Resolve it with the layout-group protocol below; do not resolve it by
assumption in either direction, and do not treat a single pair's IPC drop as
evidence of anything.

For a printer-only edit, **parse is a built-in control**: its code is unchanged, so
any instruction movement there is pure layout. A real algorithmic change instead
shows up as more *instructions* — but the converse does not hold, since a change
that moves only bytes and cache lines shows up in neither.

Anchor instruction counts on an **in-process corpus run** — `profile`
(parse+format) or `json_profile` (parse + wire-JSON write) over a directory
with `--iterations N`. A per-file `tsv parse` spawn loop (the CLI is
single-file) is a different anchor: it measures the whole CLI path including
process startup, dynamic linking, and allocator warmup per file — useful for
CLI-boundary changes, but never comparable to the in-process numbers.

For visual flamegraphs (useful for humans, not Claude):

```bash
cargo install flamegraph
cargo flamegraph --profile profiling -p tsv_debug -- profile ../corpora/collections/zzz/src/lib
```

On Debian, `perf` ships in the `linux-perf` package (there is no package named
`perf`), and unprivileged profiling additionally requires
`kernel.perf_event_paranoid <= 2` — Debian patches the kernel default to 3,
which blocks unprivileged perf entirely:

```bash
sudo apt install linux-perf
sudo sysctl kernel.perf_event_paranoid=2  # persist via a drop-in in /etc/sysctl.d/
```


**Counting a loop's cost exactly — `objdump`.** A sampling profiler prices a loop
against a denominator; a disassembly prices it per iteration, with no sampling
error and no corpus dependence. This is how the byte-scan ladder's rungs are
known: a two-target compare chain is ~13 instructions a byte, a 256-entry skip
table 6 (with two branches and **two dependent loads**), and `swar::next_byte_of`
1.5–4.5 depending on needle count.

```bash
cargo build --profile profiling -p tsv_cli -p tsv_debug
objdump -d -l --no-show-raw-insn -C target/profiling/tsv_debug > /tmp/prof.dis
# every inlined copy of a primitive, keyed on the -l source annotations
grep -n 'swar.rs:' /tmp/prof.dis | sed 's/.*swar.rs:/swar.rs:/' | sort | uniq -c
```

The loop body is the largest backward branch whose target is inside the same
region. Read its instruction count, divide by the bytes it consumes per
iteration, and compare rungs **on one binary** — a figure carried across builds or
sessions is not comparable, since inlining context changes it (the same primitive
reads 12 instructions a word in one caller and 20 in another under register
pressure).

⚠️ `-l` annotations are essential and `-C` (demangle) makes the enclosing symbol
readable; without them an inlined primitive has no name to grep for.

⚠️ Two traps when disassembling a primitive in **isolation** rather than at its
call sites. `#[unsafe(no_mangle)]` is denied by the workspace lints, so probe
functions keep mangled names; and an rlib built under `lto = true` holds only
bitcode, so `objdump` on `target/profiling/deps/lib*.rlib` prints nothing — a
probe must be reached from a real binary before it is codegen'd at all.

⚠️ **A byte-class membership test does not cost what its arity suggests, so
disassemble one before designing around it.** LLVM lowers a `matches!` (or an
OR-fold) over ASCII punctuation to a **window check plus one bit test** whenever
the members span 64 values or fewer — `add $-<base>` / `cmp` / `ja` /
`bt %reg, $<mask>` / `jae`, about five instructions no matter how many members
there are. `skip_trivia`'s four openers emit `$0x4000000000002021` based at
`0x22`; the six-byte paren-hop pre-test beside it emits `$0x40000000000020e1` at
the same base. Two consequences: **a wider byte class is usually free**, and a
hand-written bitmask "optimization" of such a test is already there — check the
disassembly before writing one.

**Proving an edit is codegen-neutral.** A comment, `debug_assert`, or const-only
change must leave `.text` byte-identical, which also proves that measurements
taken before it still describe the shipping binary:

```bash
objcopy -O binary --only-section=.text target/release/tsv /tmp/a.bin
objcopy -O binary --only-section=.text <the-binary-measured> /tmp/b.bin
cmp /tmp/a.bin /tmp/b.bin
```

⚠️ `.text` belongs to a **cargo invocation**: `-p tsv_cli` and
`-p tsv_debug -p tsv_cli` differ by ~160 B on identical source through feature
unification. Pin the invocation the way you pin the profile.

#### The ratio board: an `instructions:u` draw beside the cycles draws

A cycles board ranks source lines by what they *cost*; it cannot say what the machine is
doing with that cost. Take one more `perf record` of the **same** profiling binary with
`-e instructions:u` beside the `cycles:Pu` draws, dump both with `--sort=srcline,sym
--full-source-path`, and fold each line (and each symbol) as *cycles share ÷ instruction
share*, sorted by the **excess** (cycles share − instruction share, in points of the pass):

- a row well **above 1** is waiting — a mispredicted branch, a dependent load — and a lever
  that removes the stall can reach the row's whole excess, more than its instruction count
  says;
- a row **below 1** is throughput-bound and only fewer instructions move it.

**A row is a sample count before it is a share.** At 8 kHz a three-iteration `profile`
run over a large corpus is ~6K samples, so a 0.2% row is ~14 samples and a 0.04% instruction
row is ~3 — a ratio over those is Poisson noise, and it sorts to the top precisely because
it is noise. Read the dump's `# Samples:` header (not a line count of `perf script`'s
output, which includes every callchain frame), and take ratio draws long enough that both
channels hold ~100 samples on the rows you will read: ~30 iterations, without
`--call-graph` (a leaf-only draw is a few MB where a dwarf one is tens). The tell for a
row too thin to price is `perf annotate -s <sym>` printing nothing at all.

Calibrate before reading: fold two cycles draws of one binary against each other, and treat
any excess inside that spread (at ~50K samples, ±0.16 points on a 2.5% line and ±0.07 on
0.5–1% lines; a few tenths at ~6K) as a draw.
Read the by-symbol view beside the by-line one — an inlined stall's cycles land on the lines
that consume its result, so a by-line excess is a floor. The excess *names* the row; size the
lever with the layout group ([performance_method.md §Reading `cycles:u`](./performance_method.md#reading-cyclesu-the-offset-belongs-to-the-binary-and-it-is-code-layout)), because a stall row's win converts at
a ratio the instruction A/B cannot see — in either direction.

**Then type the row by its leaf histogram before pricing it.** `perf script -F ip,sym,symoff
--hide-call-graph` over the draw, filtered to the symbol, counts the samples per instruction
(`symoff` added to the symbol's address maps each one, at any symbol size); a ratio row whose
samples sit on its entry and its `ret` is the call boundary, not a loop, and the loop the row
was filed for may live in a *different* symbol that inlined the same helper — a comment
binary search read as one symbol's excess turned out to hold 3 of its 186 samples there and 55%
of a neighbouring symbol's. Never count a symbol's samples by grepping the callchain dump: its
return addresses count as callers.

### 5. `heaptrack` — allocation-site profiling

When `perf` shows time inside malloc/free internals, it can't say _which_
allocation sites are responsible — glibc's allocator is diffuse from the CPU
side. `heaptrack` attributes every allocation to its call site, answering
"swap the allocator" vs "fix the hot sites" (the AST-allocation design it
validated:
[architecture.md §Nested AST](./architecture.md#nested-ast-in-stores-inline-by-value-recursive-edges-by-id)).

```bash
# Record (build with the profiling profile for symbols)
cargo build --profile profiling -p tsv_debug
heaptrack -o /tmp/heaptrack_tsv target/profiling/tsv_debug profile ../corpora/collections/zzz/src/lib --iterations 2

# Bounded textual report (top allocators / peaks / temporaries)
heaptrack_print /tmp/heaptrack_tsv.zst -n 30 > report.txt

# Collapsed stacks for custom aggregation (by crate, phase, container kind)
heaptrack_print /tmp/heaptrack_tsv.zst -F allocs.folded --flamegraph-cost-type allocations -p0 -a0 -T0

# Full file:line backtraces for one site
heaptrack_print /tmp/heaptrack_tsv.zst -a1 -p0 -T0 -n3 -s8 --filter-bt-function build_chain_doc
```

Notes:

- **Allocation counts are machine-load-independent** — unlike wall time, they
  are stable across machine states. **Never read wall times off a heaptrack
  run**; the instrumentation inflates them severalfold.
- **An allocation-count cut is not automatically a wall-time win.** This is a
  traversal-bound formatter — the doc IR is walked many times (fitting memos +
  render), so storage **locality** and per-read cost can dominate `malloc`/`free`
  call count. A change that reduces allocations can be wall-neutral, or even
  *regress* format wall-time and peak memory — e.g. relocating hot,
  repeatedly-walked storage, or trading a tight contiguous `Vec` for a sparser
  arena that hurts cache density. A subtler regression is not about the data at
  all: added code (e.g. the inline-vs-heap discriminant a `Vec`→`SmallVec` swap
  inlines at each site) shifts **code placement** and can nudge hot functions across i-cache
  lines, raising the native wall while the *instruction* count stays flat — a
  code-layout artifact, not a real cost (confirm with `perf stat`, §4). It is
  corpus-dependent and can hit a corpus that barely exercises the changed path
  *harder* than one that leans on it, and it does not touch the WASM-format wall.
  Allocation count is the right gate for the
  **WASM-format** wall (allocator work in linear memory is costlier than
  native malloc, §6) *only when
  storage stays cache-dense*, and a churn signal for native — never a substitute
  for the format-phase wall A/B itself (`tsv_debug profile` native rate with
  parse as the machine-state control, plus `wasm_format_probe`). Confirm the
  wall; don't accept an alloc-count reduction as a format win on its own.
- Low `--iterations` is fine: attribution is ratio-based, and heaptrack
  overhead scales with allocation count.
- Cost types are `allocations`, `temporary`, `peak`, `leaked` — there is **no
  total-bytes-allocated axis**, so use counts as the churn metric (malloc/free
  internal cost scales with call count at typical allocation sizes) and peak
  as the footprint metric. `temporary` (freed with no intervening allocation)
  isolates pure churn.
- Folded exports are **multi-GB** (full Rust symbols × distinct stacks) —
  write them to a filesystem with room (e.g. `target/`), not tmpfs.
- The folded lines are root-first `frame;frame;...;leaf count`. Aggregating
  by the nearest first-party frame above the `alloc::`/`raw_vec` plumbing
  gives a per-site table; classifying by the plumbing frames distinguishes
  `Vec` growth / `String` / `Box`. With `--profile profiling` many small
  allocations inline the plumbing entirely, so a first-party leaf usually
  means an inlined `Vec`/`Box` alloc.
- **Caveat — the `-F` leaf over-credits pure dispatchers.** The folded leaf is
  the *symbol owning the allocation address*, so when the compiler inlines a
  small allocating callee into its caller the leaf moves up to that caller. A
  `match` dispatcher with no own buffer (e.g. `build_fragment_node_doc_impl`,
  `build_chain_doc`) then absorbs its inlined delegates' allocations and reads
  as the hot site when the real owner is a callee (one such delegate inlining a
  per-element `Vec` makes the dispatcher look like a `String`-content cluster
  when it is element-structure scratch). Before trusting a dispatcher leaf,
  cross-check it against the `-a` source-line backtraces
  (`heaptrack_print … -a1 --filter-bt-function <fn>`): `-a` expands inline
  frames with `file:line`, dis-aggregating the inlined delegates back to their
  own functions and the exact arm/line — so the apparent owner and its true
  callees separate. Leaf-attribute *then* `-a`-confirm before scoping a fix.

**Bounding an allocator swap without adding the dependency**: `LD_PRELOAD`
an alternative allocator and A/B it against glibc with paired interleaved
runs — alternate baseline/preload within each pair so machine drift cancels,
and compare pair medians, not absolute readings:

```bash
LD_PRELOAD=/usr/lib/x86_64-linux-gnu/libmimalloc.so.3 \
  target/profiling/tsv_debug profile ../corpora/collections/zzz/src/lib --iterations 20 --json
```

Run an A/A control (same binary on both sides of each pair) to calibrate the
noise floor before trusting any delta; on this workload the floor is roughly
±1–3% per metric even on a quiet machine.

### 6. `wasm_format_probe.ts` — WASM format wall-time A/B

The tools above measure the native Rust side. Allocation *counts* are
target-independent (heaptrack reads the same on either), but WASM *wall-time* is
not: `@fuzdev/tsv-format-wasm` runs on talc (the wasm32 `#[global_allocator]` in
`tsv_wasm`; std's default dlmalloc before the swap), whose per-call cost profile
differs from native glibc — so an allocation-count win can move WASM format time
even when the same change is a wash on native. The full `npm run bench` is too coarse to
see those single-digit-% moves; `benches/js/diagnostics/wasm_format_probe.ts` resolves
them.

It applies the §5 paired discipline in a single invocation: interleaved pairs
alternate which build runs first, the A/A noise floor is measured in the *same*
run (a floor from a separate run is untrustworthy — a rebuild between runs shifts
CPU frequency/thermals ~10%, dwarfing a ~1% signal), and it reports `net = A/B ÷
floor` plus the A/B `[min,max]` spread so a noisy median is visible. A corpus
byte-identity check gates it — a no-behavior-change edit must format every file
identically across the builds, or the run aborts.

```bash
# copy the artifact aside before editing (pkg/ is gitignored)
cp -r crates/tsv_wasm/pkg/all/nodejs crates/tsv_wasm/pkg/all/nodejs.baseline
# ... edit source, then rebuild and A/B:
npm run build:wasm:all:nodejs
node benches/js/roots/wasm_format_probe.ts \
  --baseline crates/tsv_wasm/pkg/all/nodejs.baseline/tsv_wasm.js
```

Defaults to `../corpora/collections/zzz/src/lib` (the corpus the native profiling tools
use, for comparability); pass a directory to override, or `--lang`, `--pairs`, `--warmup`,
`--control` (a separate identical-code copy for a two-instance floor).

Omit `--baseline` for an **A/A-only run**: no comparison, just the current
build's per-language wall time and the noise floor (`floor` ≈ 1.00). It's the
cheapest way to sanity-check the floor and capture a fresh baseline number
before starting an A/B.

```bash
node benches/js/roots/wasm_format_probe.ts
```

Two siblings cover the other WASM axes: `wasm_memory_probe.ts` measures
peak/high-water linear-memory demand per file (the axis the wall probe can't
see), and `wasm_json_probe.ts` attributes the WASM-vs-native
parse-materialization penalty (pure parse vs the tape route's write, hand-over and decode, with
`JSON.parse` of the same wire for reference). Both are documented in `benches/js/CLAUDE.md`.

### 7. `tsv_debug arena_stats` — doc-arena node population

Formats a corpus into fresh `DocArena`s and walks `borrow_nodes()`, reporting the
memory shape of the doc IR: **nodes/byte** (actual vs the `with_source_size_hint`
2/byte pre-size) with **per-file density percentiles** (p50/p90/p95/p99/max — what a
safe hint must clear), **capacity fill %** (used vs reserved node slots), the **DocNode
variant histogram** (which node kind dominates the `Vec` the render/`fits`/build
loops linearly scan), and the **DocText sub-histogram** (`Static` / `Pooled` /
`SourceSpan` / `VerbatimSpan` share of `Text`). `--reuse` instead reports the
**`reset()`-reuse high-water** — the peak retained node/children capacity across one
shared arena (as the CLI/FFI/NAPI/WASM batch drivers use), the number that shows a lower
pre-size hint doesn't grow the batch footprint (it's bounded by actual max-file usage,
not the hint). The static, load-independent counterpart to the timing/allocation
tools — "what is the arena made of and how over-reserved is it" rather than "where
does the time go". Pure Rust, no sidecar; covers `.ts` / `.svelte.ts` / `.svelte` / `.css`.

It also reports **container degeneracy** (empty/single/nested `Concat`/`Fill` — the
node-count lever) and audits the sibling pre-size (the output `String`): it prints a
per-file calibration distribution, **output/node** (the multiplier
`estimated_output_capacity = k · nodes.len()` must clear at its percentile so the dense
tail doesn't realloc). `--list-errors` prints the path + error for every file the walk
skips — `parse-fail`, or `read-fail` for an unreadable file, counted apart in the
report — the fast native first pass for finding tsv parse over-rejections (a file the
canonical parser accepts but tsv rejects is a real gap; most corpus rejects are
intentional-error test fixtures the canonical parser also rejects).

⭐ The `Static` row doubles as the **layout probe** for the address-keyed static
cache ([performance_method.md §A cache keyed on an address…](./performance_method.md#a-cache-keyed-on-an-address-makes-instructionsu-re-draw-on-every-exec)): run the same binary twice with ASLR on and
a moving `Static` count is a collision draw, not a code change. Under
`setarch -R` the whole report is deterministic, so the `Static` delta between two
binaries prices their layout term without touching the PMU.

```bash
cargo run -p tsv_debug arena_stats ../corpora/collections/zzz/src/lib ../corpora/collections/fuz_css/src/lib
cargo run -p tsv_debug arena_stats <paths> --json
cargo run -p tsv_debug arena_stats <paths> --reuse         # reset()-reuse high-water
cargo run -p tsv_debug arena_stats <paths> --list-errors   # list skipped files (parse-fail / read-fail)
```

### 8. `tsv_debug buffer_sizes` — printer buffer sizing

Histograms for tuning the TS printer's SmallVec inline capacities. Two parse-time
metrics (static AST properties): named-import-specifier count per import
(`named_specs`), and line count per multi-line block comment (the population the
parked line-offset scratch iterates). With `--features _internal_buffer_stats` (off by
default — the record hooks sit in the chain printer's hot path), each file is also
*formatted* and three printer-buffer populations are sampled at their construction
chokepoints (`tsv_ts::printer::buffer_stats`), so inline-`N` claims are measured
data, not doc-comment prose: `ChainNodeVec` (nodes per linearized chain),
`ChainGroupVec` (groups per `group_chain_nodes` call), and the leading-comment
`CommentVec` (per `collect_leading_comments` call — the type's dominant site).
A `ChainGroup` owns no buffer to size — it is a borrowed sub-slice of the
linearized chain — so it carries no population of its own, and neither does the
peeled trailing member tail, which is a pair of runs over that same buffer. Covers
`.ts`/`.svelte.ts` AND `.svelte` (the `<script>`/`{expr}` feed the same TS-printer
buffers). Prints percentiles + spill rate at candidate inline N. For sizing,
exclude the prettier/svelte test suites (edge-case skew). Pure Rust, no sidecar.

```bash
cargo run -p tsv_debug buffer_sizes ../corpora/collections/zzz/src ../corpora/collections/gro/src
cargo run -p tsv_debug --features _internal_buffer_stats buffer_sizes <paths>  # + chain/comment histograms
cargo run -p tsv_debug buffer_sizes <paths> --json
```

### 9. `tsv_debug compile_profile` — Svelte compile against the format wall

Times the Svelte compiler (`tsv_svelte_compile::compile`) per file and reports it
as a **ratio** against parsing plus formatting the same file. The ratio is the
point: it says how many times the format wall a compile costs, which is the cheap
tripwire for super-linear or rebuilt work in the compile pipeline. The design
frame is ~2–3× for an all-linear pipeline.

The two rows deliberately keep different shapes, so the number means what it says:
`compile` is the whole **cold per-call** cost (the compiler has no warm arena-reuse
entry point, so that *is* its production shape), while `parse + format` reuses a warm
`DocArena` across iterations (the `profile` command's shape). **Compare ratios only against ratios
from this same command** — never against a raw timing from `profile`.

Refusals and parse failures are counted, not timed. Any compile self-check failure
(`CorruptOutput`, `TypeErasureLeak`, `GeneratedNameMissing`) is a compiler bug: it prints
`COMPILER BUG <path>: <error>` and fails the run. Pure Rust, no sidecar; run with `--release`
for anchors.

```bash
cargo run --release -p tsv_debug -- compile_profile tests/fixtures_compile
cargo run --release -p tsv_debug -- compile_profile ../svelte/packages/svelte/tests/runtime-runes
cargo run --release -p tsv_debug -- compile_profile <paths> --iterations 20 --json
```

Because the ratio is relative to the corpus it ran on, a compiled corpus that
*grows* (a refusal class getting unlocked) reshapes the denominator — so an anchor
is only comparable to another anchor over the same corpus.

### 10. `tsv_debug ast_census` + `tsv_debug type_sizes` — the density pair

The two inputs every AST-density decision needs, and the reason they are one
section: a lever that narrows a type is worth **population × bytes saved**, and
neither factor can be reasoned out. Width is not population — the widest node
enum in the tree can be two percent of the traffic — and population is not
width, so ranking by either alone mis-ranks the ladder.

`type_sizes` prints the `size_of` / `align_of` board for every public AST type
in `tsv_ts` / `tsv_svelte` / `tsv_css` plus the foundation types, widest first,
with `size_of::<Result<T, Error>>()` beside each (a payload of at least 16
bytes whose `Result` is wider has no niche for the error and pays a word on
every fallible return — those rows are starred). `--min` / `--top` / `--group`
trim it; `--json` for scripting. It complements the in-crate
`const _: () = assert!(size_of::<T>() == N)` guards rather than replacing them:
those pin the few widths a change must not move, and this makes the rest
*visible*, so a type that grows shows up as a row that moved. An exact width is
rustc's layout rather than a guarantee, so those guards compile in the test build
only (`cargo test` fails on a moved pin, a consumer's build never does), and the
wasm32 widths are pinned in `tsv_wasm`, compiled for wasm32 by `typecheck:wasm32`;
only the niche guards a `#[repr(transparent)]` guarantees (`Error` and its
`Result<()>`, `Option<GroupId>`) and `PackedF64`'s `repr(C, packed(4))` size and
alignment stay in every build. The `<=` bounds (`ShareEntry`, `PeeledTail`), upper
bounds a smaller layout still satisfies, are test-build guards too: at zero slack, a
toolchain that lays either out wider must fail `cargo test`, not a consumer's build.
The AST width pins are written `STORE_CHECK || size_of::<T>() == N`, so a test build
carrying `_internal_store_check` (`test:audits`, and `lint`'s `--all-features` pass) skips
them: its handles are wider.

`ast_census` counts, per node kind, what a parse over a corpus actually builds.
`--bytes` joins each row against that board by name and prints `count × size`,
which is the slot-megabyte column a density lever is ranked by, plus the
corpus's total slot bytes against its source bytes. `--slots` adds a
`Parent.field -> Child` tally, which is what separates one struct's two
populations — an object literal's `Property` from a destructuring pattern's, the
same Rust type and so the same row without it. `--arity` adds each array field's
list-length distribution (`Parent.field`: lengths 0, 1, 2, 3+, the 3+ tail split
3-8 / 9-16 / 17+, the longest list, and total lists and elements; what a wire
row can't say about the internal slice is in the command's module doc). `--min` /
`--top` / `--json` as above.

```bash
cargo run -p tsv_debug type_sizes --min 96              # the wide end of the board
cargo run --release -p tsv_debug -- ast_census ../corpora/collections/fuz_app/src --bytes --top 20
cargo run --release -p tsv_debug -- ast_census ../corpora/collections/fuz_app/src --slots
cargo run --profile corpus -p tsv_debug --features _internal_ast_census -- ast_demand_census ../corpora/collections  # what the parsers allocate per store-backed type, against what the tree keeps
```

⚠️ **Counts come off the wire AST**, which the writer emits by walking the
internal AST once, one object per node — so a count is the parser's own
construction count for every node the wire names. The blind spot is an internal
node the writer does not name: `ParenthesizedExpression` and `CommentBoundPair` are
`Expression` variants it prints *through* (so a census of `Expression` values is
a lower bound, short by exactly the parenthesized ones), and the slot enums
(`ForInit`, `ArrowFunctionBody`, `AttributeValue`) are field types rather than
emitted objects, reachable only through `--slots`. Every container the density
ladder asks about is a named wire node and is counted exactly.

⚠️ **A census counts values; a `?`-ladder charges per level.** The `count ×
size` column ranks a type by where its values come to *rest*, which under-counts
one the parser returns BY VALUE up a deep precedence ladder — its width is then
paid once per level and not once per node. Narrowing a by-value-returned
`TSType` 112 → 80 B outmeasured a `Statement` rung carrying ~3× its slot
megabytes, by ~1.6× on every corpus; returning an id (`TyRet`) from the type
parser's `?`-chain closes that channel for types. The instrument that reads the
per-level channel directly is the stack the deepest accepted input of a shape needs
([cli.md §Recursion Depth](./cli.md#recursion-depth)), worth a look before
ranking two rungs a slot census puts close together.

The same query answers a non-perf question: pointed at `tests/fixtures`, the
census says which node kinds the fixture tree never exercises.

What a format then dispatches on is a separate count: `cargo run --profile corpus -p tsv_debug --features _internal_audits -- build_visit_census ../corpora/collections` reports doc-build dispatches per language and dispatch family, each one a dispatch and not an edge read (its module doc states what it does not see).

### 11. `tsv_lang::census` — instrumented counters behind a cargo feature

The question a board cannot answer: **how often does this loop run, how long are
its runs, and how often does this predicate return true?** A board row says where
the samples land; only a counter says what the code did to earn them. This is the
harness for that.

`tsv_lang::census` is `add(index, n)` / `hit(index)` / `hit_if(index, cond)` over
64 static `AtomicU64` counters, plus `report()`, which `tsv_debug profile` and
`tsv_debug json_profile` call after their tables. A session adds call sites at the
code it is pricing, names them in the `LABELS` slice in `census.rs`, and reads
`census,<name>,<value>` lines off stderr:

```bash
# in the crate being priced:
#   tsv_lang::census::add(0, 1);                 // one call
#   tsv_lang::census::add(1, run_len as u64);    // its bytes
#   tsv_lang::census::hit_if(2, matched);        // and whether it found anything

cargo run --release --features _internal_census -p tsv_debug -- profile <corpus> 2>&1 >/dev/null \
  | grep '^census,'
```

**The feature gate is the point.** With `_internal_census` off (the default, and what every
production artifact and every perf build uses) each entry point is an empty
`#[inline]` function and `LABELS` is empty, so an instrumented tree is inert — the
census and the measurement can share one working tree instead of the
revert-before-measuring dance. Prove it the way this file already prescribes for
any post-measurement edit: `objcopy -O binary --only-section=.text` on both, then
`cmp`. Unlabelled non-zero counters still print as `c<index>`, so a forgotten
label loses a name and never a number.

⚠️ **A census sizes the instruction channel, never cycles.** It says how much work
a site does; an out-of-order machine hides much of it. Find with a census, size
with the layout group.

⚠️ **Census the axis the transformation's cost actually runs on.** For a scan that
means the run-length distribution *with the byte mass per bucket* and the region's
trailing run — a mean hides a bimodal population, and an exit histogram cannot see
the run from the last exit to the region's end at all. For a predicate it means the
**success rate**, not just the call count: a predicate that never fires is pure
cost, and — the sharper case — a path documented as "cold" is usually cold in its
success rate while its cost follows its call rate. Both rules were learned by
getting them wrong.

## Profile-guided builds

The shipped CLI and N-API addon, and every native row the bench times, are profile-guided
([benchmarks.md §Fairness caveats](benchmarks.md#fairness-caveats), the PGO entry). The
profile-use build also turns on LLVM's ext-TSP block placement, which postdates the
measurement below. The rest of the recipe — training on the snapshot's own collections,
LLVM's cost-benefit inliner off in the profile-use build — rests on one measurement,
recorded here because the bench shows no plain native row to compare against:

**Measured 2026-11-05 on rustc 1.94.1** — an older toolchain than the pin in
`rust-toolchain.toml`, so the figures are that toolchain's reading of the recipe, not the
current one's — one machine (AMD Ryzen 7
5800X, `performance` governor, boost on, frequency unpinned), the machine's quiescence
checked before and after (the instruction and task-clock spread of repeated pinned runs). Both binaries trained on the own collections and
measured on the held-out third-party set; each PGO output graded byte-identical to the plain
build's. Eight rounds, arm order rotated each round, medians (IQR ≤ 1% outside CSS). The
CLI rows run `tsv format --check --jobs 1` and a per-file `tsv parse`, pinned to one core;
the addon rows are in-process steady state after two dropped warm-ups; the end-to-end rows
are `hyperfine -N` over the whole set, three rotated rounds of ten runs.

| plain → PGO (cost-benefit inliner off) | CLI | addon |
| --- | --- | --- |
| stripped size | +20.3% | +22.0% |
| format, all languages | −19.5% | −23.5% |
| parse, all languages | −0.8% | −4.8% |
| end to end, one job | −20.0% | — |
| end to end, default pool (`cli.js` for the addon) | −16.6% | −9.1% |

Default PGO (the inliner on) measured −13.8% / −16.8% on format but **+3.9% / +3.8% on
parse** at +47.7% / +43.4% size: it retires fewer instructions and loses them back to
i-cache misses (2.3× plain's on the addon's TypeScript parse, against 1.18× with the
cost-benefit inliner off). The size bands in `scripts/validate_napi_artifact.ts` (`--pgo`)
are what catch that inliner coming back on.

`perf:ab` keeps comparing PLAIN builds: a profile retrained for each side would
make every A/B a draw of two trainings (the profile's bytes vary run to run), so source
changes are graded without PGO and the bench reports what ships.

## Measurement Process

How a change is measured, gated and reviewed is its own doc, [performance_method.md](./performance_method.md): what to record before and after an optimization, the gates (`npm run perf:gate`, `npm run perf:ab`, `npm run branch:report`), and the measurement lessons.

## WASM bundle size

The `tsv_wasm` crate produces three WASM binaries via its `format`, `parse`,
`strip` and `imports` cargo features, each published as a separate npm package:

- `--no-default-features --features format` → `@fuzdev/tsv-format-wasm` (format only)
- `--no-default-features --features parse` → `@fuzdev/tsv-parse-wasm` (parse only)
- the default features (all four) → `@fuzdev/tsv-wasm` (full tool + `tsv` bin)

`binary_sizes.ts` in the bench runner reads the three
`pkg/<variant>/deno/tsv_wasm_bg.wasm` files and reports them side-by-side, with
gzipped wire size alongside raw on-disk size; current numbers land in the bench
report (`benches/js/results/report.<runtime>.md`).

Gzipped numbers come from `gzip -c` (system default level 6), matching
npm-tarball wire reality and `scripts/patch_npm_package.ts`. The parse feature
adds the wire writer's tape copy (which fuses in the byte→char offset translation); the
format feature adds the printers (which the parse-only build drops at link
time); the AST crosses the JS boundary as the binary tape, a `Uint32Array` view of linear
memory the generated decoder reads (no `serde_wasm_bindgen`, no JSON text). All builds run
wasm-opt with explicit bulk-memory + nontrapping-float-to-int flags.

Build all three before running benches so the sizes appear in the report:

```bash
npm run build:wasm:deno           # format-only → pkg/format/deno/
npm run build:wasm:parse:deno     # parse-only → pkg/parse/deno/
npm run build:wasm:all:deno       # full (executed by the bench) → pkg/all/deno/
```

## Future tools (reach for when needed)

These aren't set up yet but may be useful for specific investigations:

- **Criterion microbenchmarks** — statistical rigor for isolated hot functions
- **Custom counters** — `fits()` call counts (when investigating algorithmic
  issues; doc-node counts are already covered by `arena_stats`, §7, and AST-node
  populations by `ast_census`, §10, and ad-hoc counts by `tsv_lang::census`, §11 — reach for those before wiring a throwaway
  counter table into the parser)

## Baselines and tracking

Methodology and tooling above are evergreen; corpus benchmark results land in
the per-runtime `benches/js/results/report.<runtime>.{json,md}` siblings
(`report.deno.*` / `report.node.*` / `report.bun.*`).

Wall-clock readings vary several-fold with machine state (CPU frequency scaling
and concurrent load) — trust only quiet-machine runs, and prefer per-byte rates
and relative profile shares as the portable metrics. Because the corpus changes
over time, compare per-byte rates rather than wall totals across runs.

Two failure modes that pass a CPU-idle check: a run started within minutes of a
long all-core compile can read 20–30% slow on a laptop even with the governor at
`performance` and nothing else running (package heat clamps sustained boost, and
recovery is minutes, not seconds); and two sessions' "quiet machines" are not
the same machine (recorded anchors have disagreed ~5% with a same-binary rerun).
So a cross-session anchor comparison is a *hypothesis generator only* — any
regression or win claim needs an interleaved same-session A/B of two binaries,
which cancels both effects.
