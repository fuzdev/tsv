# test262 Integration for Parser Testing

Integration of the ECMAScript conformance test suite (test262) to validate tsv's TypeScript and JS parser against ~50,000 JS test cases. Every test is read as JS, as `tsv` reads a `.js` file.

## Goal

Use test262 to validate that tsv's parser correctly:

1. **Accepts valid syntax** - All tests without `negative.phase: parse` should parse successfully
2. **Rejects invalid syntax** - Tests with `negative.phase: parse` should fail to parse

## Current Results

Regenerate with `cargo run -p tsv_debug test262` (expects a test262 checkout
at `../test262`); refresh this list when the parser or the test262 snapshot
changes — at minimum per release. Counts below are from a snapshot of ~49k
discovered tests (48,274 graded after skips).

- Positive (should parse) — 43,739 passed, 0 failed
- Negative (should reject) — 2,446 passed, 2,089 failed

- **Overall**: 46,185/48,274 (95.7%)
- **Positive pass rate**: 100% — every test tsv grades and that should parse does,
  graded through every run the test declares (see [Strictness and the goal
  axis](#design-decision-module-strict-script-by-directive-annex-b-out))
- **Skipped**: 862 (Annex B: 790, runtime: 38, resolution: 34)

The remaining negative failures are early-error *under-enforcement* (programs that
parse under the syntactic grammar but the spec rejects semantically — duplicate
params, strict-mode-only restrictions, etc.), deferred to a future diagnostics layer by
design, not parser bugs.

**Read the negative number against what the parser DEFERS, not against its last
snapshot.** It moves with deliberate permissiveness as much as with bugs: widening
`let` / `yield` / `await` as names — the single largest deferred family, described
below — has moved it by hundreds across releases with every positive still green,
and refusing a construct in strict code moves it the other way. A negative shift is a
*finding* only when the construct is one tsv claims to reject; the positive side is
what the release gate holds.

**Release gate.** `npm run conformance:test262` (the `test262 --gate` mode,
folded into `conformance:all` and run by `publish.ts` Step 3b) gates exactly the
**positive** side: it fails on any positive-parse regression, or a shift in the
pinned positive-pass count (`POSITIVE_PASSED_PIN` in the command, mirrored by
`TEST262_POSITIVES_PIN` in `benches/js/lib/gate_counts.ts`). The negative failures
above are the deferred early-error frontier — **reported, not gated** — so a bare
`test262` run exits non-zero (a diagnostic) while the scoped `--gate` run is green.

**Feature filtering.** Tests whose `features:` frontmatter names a syntactic
proposal tsv does not implement are skipped, not graded — scoring them as parse
failures would measure scope, not a conformance gap. See [What We Skip](#what-we-skip).

**Positive parse conformance is 100%** across every run each test declares (the run table in
[Strictness and the goal axis](#design-decision-module-strict-script-by-directive-annex-b-out)). _(Methodology for any future failure: parse each
`../test262/<path>` with `canonical_parse` and bucket on whether it yields an AST.)_

**tsv's positive conformance exceeds the drop-in oracle** in several places —
constructs acorn rejects but the spec accepts, which tsv parses per spec. Each is
pinned by a fixture (fixtures-first per the repo TDD gate):

- **Rest parameter with a destructuring pattern** — `function f(...[a, b]) {}` /
  `function f(...{ a }) {}` (a rest element can be a `BindingPattern`, not only an
  identifier).
- **`for await` with an async LHS** — `for await (async of [7])` parses `async` as an
  `IdentifierReference`, while plain `for (async of …)` stays rejected (the for-of
  `[lookahead ∉ { async of }]` restriction).
- **Decorated class *expression*** — `x = @dec class {}` (decorators in expression
  position, not only statement position); the assignment breaks after `=` with each
  decorator on its own line, like prettier.
- **Tagged-template invalid escapes** (ES2018) — tolerated in a tagged template
  (cooked `undefined`, raw preserved).
- **`[+In]` for-header reset** — the for-init disables `in` (`[~In]`), but nested
  sub-expressions restore `[+In]` (computed class member name, ternary consequent,
  dynamic-import argument, function/class bodies). The formatter parenthesizes an `in`
  anywhere under a for-init (matching prettier), keeping it distinct from the
  `for (x in y)` separator.
- **Unicode identifiers per `ID_Start` / `ID_Continue`** — ECMAScript keys identifier
  validity on the `ID_*` properties (ecma262 §sec-names-and-keywords → UAX #31), a
  superset of `unicode-ident`'s `XID_*` sets: the `Other_ID_Start` voiced/semi-voiced
  sound marks (`゛` U+309B, `゜` U+309C) plus letters whose NFKC decomposition leaves
  the set (U+037A, U+0E33, U+0EB3, the halfwidth katakana marks, the Arabic
  ligature/presentation forms).
- **Hashbang line/paragraph-separator terminators** — a `#!…` comment ends at U+2028 /
  U+2029, like any other LineTerminator.
- **ECMAScript-exact inter-token whitespace** — U+FEFF (ZWNBSP) is WhiteSpace and is
  skipped mid-stream, not only as a leading BOM, while U+0085 (NEL), which ECMAScript
  excludes, is not.
- **do-while ASI** — a `;` is inserted unconditionally after the `)`
  (`do x; while (c) y`).
- **`undefined` as an ordinary identifier** — a valid binding name (`var undefined`)
  and assignment target (`undefined = 12`), modeled as an `Identifier` like acorn
  rather than a literal.
- **`new import.meta()`** — `import.meta` is a valid `new` callee (a MetaProperty),
  while `new import(…)` stays rejected.
- **`await` as an identifier in a Script** — `var await = 1`, `function
  foo(await)`, `await => x`, `class await {}`, `await:` / `break await` / `continue
  await` labels, `({ await })` shorthand, `catch (await)`, `function await(){}`,
  `new await()`, and the `static-init-await` nests. tsv grades these at `Goal::Script`,
  where `await` is an ordinary identifier in a `[~Await]` context; the same
  `await_is_identifier` read sites are gated the other way at `Goal::Module` /
  `[+Await]`, where `await` stays reserved (so `function await(){}` is rejected in a
  module, matching acorn). This makes tsv more spec-correct than acorn-*as-module*,
  which is module-only. See [Strictness and the goal axis](#design-decision-module-strict-script-by-directive-annex-b-out).

A few **TypeScript-specific** constructs round out drop-in parser coverage — acorn
accepts them and tsv matches. They are off the test262 radar (the suite is pure
ECMAScript), so they don't move the counts above, but each is pinned by a fixture:

- **`export import X = …`** — the export form of an import-equals re-export
  (`export import NS = A.B` / `export import NS = require('m')`), entity-name and
  `require(…)` references alike (`TSImportEqualsDeclaration` with `isExport`).
- **A PARENTHESIZED type assertion as an assignment target** — `(x as T) = 1`,
  `(x satisfies T) = 1`, `(<T>x) = 1`, chained `(x as A as B) = 1`, member inners,
  compound `(x as T) += 1`, and the destructuring-element forms `[x as T] = y` /
  `({ a: x as T } = y)`; `x! = 1` needs no pair, a non-null being a member postfix. tsv
  keeps the assertion node, in the wire (`left: TSAsExpression`, as acorn) and in the
  formatter (prettier's `(x as T) = 1`). The pair is load-bearing: a BARE assertion
  target (`x as T = 1`) is no `LeftHandSideExpression`, so no production derives the
  assignment and tsv rejects it as tsc's parser does ([conformance_svelte_ts.md
  §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections), "A bare type
  assertion as an assignment target"). An assertion wrapping a *pattern*
  (`([a, b] as T) = c`) and the no-declaration for-in/of head (`for (a as T of b)`) are
  the deferred class too, cataloged there; a binding position rejects.
- **`export as namespace Foo`** — the TypeScript UMD global export declaration
  (`TSNamespaceExportDeclaration`), at the top level and inside `declare module`.

`yield` is unaffected by the goal axis — its strict-mode bar is identical under
`Script` and `Module`. That bar is a **Static Semantics early error**, not a
production (§sec-identifiers writes `BindingIdentifier[Yield, Await] : Identifier |
`yield` | `await`` with no guard, and puts the `[Yield]` restriction in the early
errors so ASI cannot split `let ⏎ await 0;`), so tsv defers it and parses `yield` —
and `let`, barred by the same strict-mode bullet — as a name everywhere, in both the
`BindingIdentifier` and the `IdentifierReference` spelling. `await`'s `[Await]`
parameter is the same shape and likewise deferred; its **goal** bullet is the one
early error in the family tsv enforces, which is what makes the goal axis
observable. Together these are the single largest family of negative failures below.

What tsv does *not* defer is the guards the same productions carry:
`IdentifierReference` and `LabelIdentifier` both read `Identifier | [~Yield] yield |
[~Await] await`, so inside a generator or async function the word is the operator
and the name reading is unreachable rather than merely invalid. The sloppy-mode
constructs of the **core** grammar are in scope and graded — `with`, the leading-zero
numeric literals, the legacy string escapes, all accepted in sloppy Script code and
rejected once the source is strict. What stays out of scope (skipped, not graded as
failures) is the **Annex B** grammar, the web-browser-host extensions tsv declares
itself outside of (`f() = g()`, `for (var a = x in b)`, HTML-like comments — the
`noStrict` tests under `test/annexB/`; see [Strictness and the goal axis](#design-decision-module-strict-script-by-directive-annex-b-out)),
and **plugin-gated syntax** not in the oracle config (some decorator forms).

Most negative failures are the early-error under-enforcement noted above (duplicate
parameter names, strict-mode-only restrictions, their escaped spellings included — the largest
single family being `let` / `yield` / `await` as names) — tsv enforces the
syntactic grammar; early-error enforcement is future diagnostics-layer work.

A smaller share are genuinely _syntactic_ over-acceptances — the grammar
itself forbids the construct — which tsv rejects. The rest-element
constraints: a rest/spread element must be the
final element of a parameter list (value and TS function-type) or an
array/object destructuring pattern (binding and assignment targets), with no
element or trailing comma after it and no default initializer — so
`function f(...a, b)`, `function f(...a, ...b)`, `[...a, b] = c`,
`{...a, b} = c`, `[...a = 1] = c`, and the trailing-comma form `[...a,] = c` /
`{...a,} = c` are all rejected, matching acorn. The trailing comma is
recovered from a `spread_trailing_comma` flag the array/object literal parser
records (the literal itself is valid, so the parser can't reject it outright;
the cover-grammar conversion consults the flag). A for-in/of destructuring LHS
is routed through the same cover-grammar conversion (`refine_assignable`), so
the rest constraints hold there too (`for ([...a, b] of y)`,
`for ([...x = 1] of y)`, `for ({...a, b} of y)` are rejected) — matching the
spec's "an `ObjectLiteral`/`ArrayLiteral` for-in/of LHS must cover an
`AssignmentPattern`" rule, which additionally drops invalid non-pattern LHS
targets like `for (a + b of y)` and `for ((a, b) of y)`. A still-open adjacent
gap is the object rest _target_ shape — `({...[a]} = c)` / `const {...[a]} = c`
(the spec forbids an `ArrayLiteral`/`ObjectLiteral` target on an object rest,
and a `BindingRestProperty` must be a plain identifier) — a separate
constraint left over-accepted.

tsv also enforces the **`[no LineTerminator here]` restricted productions**: a
line terminator between an arrow's parameters and `=>` (`(a)⏎=> x`), a conditional
type's check type and `extends` (`U⏎extends T ? 1 : 2`), a type predicate's
parameter and `is` (`x⏎is T`), or a definite-assignment binding and `!`
(`let x⏎!: T`) is a syntax error — matching acorn-typescript's
`hasPrecedingLineBreak` guards (a line comment in the gap counts, since it ends in
a newline). And three **positional grammar** rules: a for-in/of head binds exactly
one declarator (`for (let a, b of x)` rejected), a labeled statement's body is a
`Statement` or `FunctionDeclaration` and never a lexical/class declaration
(`a: class C {}`, `a: let x = 1`, `a: function f(){}`, `a: function f(): void`
rejected; `a: var x = 1`, `a: enum E {}` and ordinary statements accepted), as is the single `Statement` of an
`if` arm, a loop body or a `with` body (`if (a) const x = 1;`, `while (a) class C {}`,
`if (a) function f() {}` rejected; the TypeScript declarations acorn accepts there,
`declare` forms and `abstract class` among them, accepted), while what every such position
also settles is the reading of `let`: the `IdentifierReference`
(`a: let ⏎ x = 1;` is two statements, as `for (let in o)` is an expression head),
with `let [` left no reading at all (`if (a) let [a] = b;` rejected), and
`import`/`export`
declarations appear only at the module top level or inside a TS
`namespace`/`module` body (`{ import x from 'y' }`, `function () { export … }`,
`if (c) import …` rejected, while `import(…)` / `import.meta` expressions stay
valid in any position).

tsv also enforces the **numeric-literal lexical grammar**. A
`NumericLiteralSeparator` (`_`) must sit between two digits, so it is rejected at
the start of a digit group, at the end, when doubled, or adjacent to a
prefix/`.`/`e` (`0x_12`, `12_`, `1__2`, `1.5_`, `1e_3` rejected; `1_000`,
`0xff_ff`, `1_000.000_5`, `1_000e1_0` accepted). A radix literal must carry at
least one digit after its prefix (`0x`, `0b`, `0o` with no digits rejected). And
the BigInt suffix `n` attaches only to an integer-form literal — never to a
fraction or exponent (`1.5n`, `1e3n` rejected; `123n`, `0xffn`, `0o7n`, `1_000n`
accepted) — matching acorn's "Identifier directly after number". Two adjacent
edges reject too: `0_1` (a separator in a legacy-octal-shaped literal) and `5.n`
(an identifier directly after the number, never member access `(5).n`). A `\u{…}`
string escape must be terminated with `}`
(`'\u{41'` rejected).

Three **TypeScript-grammar** over-acceptances are likewise rejected. A mapped-type
`+`/`-` modifier is a single optional sign that must be followed by `readonly`
(key position) or `?` (value position): a stray sign (`{ [K in S]+: V }`,
`{ +[K in S]: V }`, `{ -+readonly [K in S]: V }`) is a syntax error, not a
silently dropped token. An `import X = …` reference must be `require('…')` or an
entity name (`A.B.C`): a string/number/empty reference (`import x = 'foo'`,
`import x = 5`, `import x =`) is rejected.

## Scope

### What We Test

- **Positive tests**: Parse should succeed (no syntax errors)
- **Negative parse tests**: Parse should fail with a syntax error

### What We Skip

- `negative.phase: runtime` - Requires execution
- `negative.phase: resolution` - Requires module resolution
- **Annex B** — a `flags: [noStrict]` test under `test/annexB/`: the
  web-browser-host layer, a declared non-goal for tsv, which is not a web browser host
  ([Annex B is the one declared exclusion](#design-decision-module-strict-script-by-directive-annex-b-out)).
  The skip is keyed on `noStrict` **and** the subtree, never the subtree alone: the
  other files under `test/annexB/` are mostly `built-ins/` runtime library tests
  (`String.prototype.substr`, `escape`, the RegExp extensions) plus `language/` tests of
  Annex B *semantics* over core syntax (catch-variable redeclaration, `document.all`),
  and those grade as ordinary tests — the HTML-like-comment tests among them are
  `negative: phase: runtime` and fall to the runtime skip first
- `flags: [raw]` together with `flags: [onlyStrict]` - contradictory metadata (a raw
  test forbids the source modification the strict run needs), refused as a counted skip
  rather than graded under either reading; no test in the pinned checkout carries it, so
  the count is a tripwire for the suite changing shape
- `features:` naming an **unimplemented syntactic proposal** - skipped in both
  polarities so the score reflects conformance on syntax tsv aims to support, not
  unimplemented scope. The skip set lives in
  `crates/tsv_debug/src/test262/frontmatter.rs` (`UNIMPLEMENTED_FEATURES`) and is
  **currently empty** — tsv parses the import-phase proposals
  (`source-phase-imports` / `source-phase-imports-module-source` / `import-defer`:
  `import.source(…)`, `import.defer(…)`), so their files count — a deliberate divergence
  from acorn, which rejects them (see
  [conformance_svelte_ts.md](./conformance_svelte_ts.md#import-phase-proposals)). Add a name here when tsv meets a new proposal it
  doesn't parse; drop it once it lands.
- `*_FIXTURE.js` files - Module dependencies, not standalone tests

### Test Directories

- `test/language/` — ~23,659 — Primary - language syntax
- `test/built-ins/` — ~23,039 — Secondary - valid syntax in test bodies
- `test/annexB/` — ~1,086 — Tertiary - web compat features; the 790 `noStrict` ones are skipped (see above), the rest graded
- `test/staging/` — Various — Skip - in-progress proposals

## Design

### Location

`crates/tsv_debug/src/cli/commands/test262.rs` - the test262 command in tsv_debug

### Command Interface

**Pinned counts.** Unfiltered runs enforce exact pinned counts — discovered
test files (`DISCOVERED_PIN`) and, under `--emit-manifest`, the graded
strict-subset size (`GRADED_MANIFEST_PIN`), both in `test262.rs`. Any move
fails with expected-vs-got: a `../test262` pull or a change to the
skip/feature-filtering logic must be re-pinned deliberately, never absorbed
silently. Same ritual as `benches/js/lib/gate_counts.ts` (see
[gate_counts.md](gate_counts.md)); filtered runs skip the pins.

```bash
# Basic usage
cargo run -p tsv_debug test262                     # Run all tests (default: ../test262)
cargo run -p tsv_debug test262 --path /path/to/test262  # Custom path

# Filtering
cargo run -p tsv_debug test262 language/expressions     # Filter by path pattern
cargo run -p tsv_debug test262 --list                   # List tests only
cargo run -p tsv_debug test262 --negative-only          # Only parse-error tests
cargo run -p tsv_debug test262 --positive-only          # Only should-parse tests

# Output control
cargo run -p tsv_debug test262 --verbose                # Show all results
```

### Frontmatter Parsing

Pure string operations, no regex dependency. The YAML frontmatter has these key fields:

```yaml
/*---
features: [BigInt, class-fields-private]   # Optional array
flags: [async, module, onlyStrict]         # Optional array
negative:
  phase: parse                             # parse | runtime | resolution
  type: SyntaxError                        # Error type
---*/
```

Algorithm:

1. Extract block between `/*---` and `---*/`
2. Parse line-by-line: `features:`/`flags:` as arrays, `negative:` as a block with `phase:` and `type:`
3. Handle edge cases gracefully (multiline arrays, quoted strings, missing frontmatter, BOM) — log warning and skip on failure

See `crates/tsv_debug/src/test262/frontmatter.rs`.

### Test Execution Flow

```
1. Discover tests
   - Walk test262/test/ directory
   - Filter out *_FIXTURE.js files
   - Apply path filters if specified

2. For each test file:
   a. Read file content
   b. Extract frontmatter
   c. Determine test type:
      - negative.phase == "parse" → expect failure
      - negative.phase == "runtime"|"resolution" → skip
      - no negative field → expect success
   d. Determine the declared run(s) from `flags`:
      - module      → one Module parse
      - onlyStrict  → one Script parse, "use strict"; prepended
      - noStrict/raw → one sloppy Script parse of the file's own bytes
      - no mode flag → TWO Script parses, sloppy and strict
   e. Parse with tsv_ts::__private::parse_as(), once per declared run
   f. Compare result with expected — a two-run test must agree with it in BOTH
      runs, and a disagreement between the runs is reported as its own failure

3. Aggregate results
   - Passed: Result matched expectation
   - Failed: Result didn't match expectation
   - Skipped: Runtime/resolution tests, or parse failure

4. Report summary
```

### Module Structure

```
crates/tsv_debug/src/
├── cli/commands/
│   ├── mod.rs              # Registers the test262 subcommand
│   └── test262.rs          # Test262Command + Test262Executable
└── test262/                # Test262 support module
    ├── mod.rs              # Public API
    ├── discovery.rs        # Find test files
    ├── frontmatter.rs      # Parse YAML frontmatter (pure string ops, no regex)
    └── runner.rs           # Execute tests
```

## Output Format

Numbers below are illustrative — the live run prints current counts (the
latest full-suite results are in [Current Results](#current-results)).

### Default (Summary)

```
test262 validation
==================
Path: ../test262

Found 49136 test files

Processing: 49136/49136

Results:
  Positive tests: 43739 passed, 0 failed
  Negative tests: 2446 passed, 2089 failed
  Skipped:        862 (Annex B: 790, runtime: 38, resolution: 34)

Pass rate: 46185/48274 (95.7%)
```

### Verbose (Failures)

`--verbose` lists each failure under a `Failures:` block. The remaining failures are
negative early-error under-enforcement (programs that parse syntactically but the spec
rejects semantically); filtering to one shows the format:

```
test262 validation
==================
Path: ../test262

Found 49136 test files
Filtered to 1 tests matching: RegExp/property-escapes/binary-property-with-value-ASCII_-_F.js

Processing: 1/1

Failures:
---------
test/built-ins/RegExp/property-escapes/binary-property-with-value-ASCII_-_F.js
  Expected: Parse error (phase: parse)
  Got: Parse success

Results:
  Positive tests: 0 passed, 0 failed
  Negative tests: 0 passed, 1 failed

Pass rate: 0/1 (0.0%)
```

## Design Decision: Module Strict, Script by Directive, Annex B Out

**tsv grades every run each test declares, in the mode the suite declares it in.**
Strictness is a property of the source text, not of the runner: Module code is strict
by definition, and Script code is strict exactly once its directive prologue holds a
`"use strict"` (the parser's side of it starts at
[§Where the parser reads strictness](#where-the-parser-reads-strictness)).
That is the whole model, and the flags map onto it directly
(test262/INTERPRETING.md §Strict Mode, §flags). A test can carry more than one, so
they are read in precedence order: `module` outranks every other flag (a
`[module, raw]` test — `test/language/comments/hashbang/module.js` is one — is a
single Module parse of the file's own bytes, so `raw` is honored by construction),
and the three shapes on which the strict prefix cannot be applied honestly are
**refused** rather than graded — `onlyStrict` together with `noStrict` (opposite single
runs), `raw` together with `onlyStrict` (a source that may not be modified, graded only
through a modification), and a byte-0 hashbang or BOM on a test with a prefixed run (the
prefix moves it off byte 0, where it is a different program; the suite's eight hashbang
tests are all `raw` or `module`, so none is prefixed). The suite carries none of the
three today; a counted `strict-prefix conflict` skip bucket is what keeps that a checked
fact rather than an assumption:

| `flags` | run(s) tsv grades | source | goal |
| --- | --- | --- | --- |
| `module` | one | the file | `Module` (strict by the goal) |
| `onlyStrict` | one | `"use strict";\n` + the file | `Script`, strict |
| `noStrict` | one | the file | `Script`, sloppy |
| `raw` | one | the file, verbatim | `Script`, sloppy |
| *(no mode flag)* | **two** | the file, and the file behind the prefix | `Script`, sloppy **and** strict |

**A mode-unflagged test is graded twice.** test262 requires such a test to run in
both modes and declares the verdict identical in each, so grading it once would
throw half the test away — and half of it is exactly where a strictness bug lives.
The runner parses both and holds the test to its own claim: a positive passes only
if **both** runs accept, a parse negative only if **both** reject. When the two runs
disagree the claim itself is what fails, so the runner reports that as its own
failure kind (`ModeDisagreement`, naming the run that rejected) rather than a plain
accept/reject miss — a disagreement says tsv's strictness model, not the source, is
what differs between the runs. The full suite currently produces none.

**A `flags: [onlyStrict]` test is graded through the harness's own transform.** Such a
test declares a single run, the strict one, and test262-harness produces it by inserting
`"use strict";\n` as the initial character sequence of the source
(test262/INTERPRETING.md §Strict Mode) — the tests never carry the directive themselves.
The runner prepends the same string (`strict_source` in
`crates/tsv_debug/src/test262/runner.rs`, the one spelling of the transform, used for
the strict half of a two-run test too), so what tsv parses is what the suite means by
the test rather than the file alone. A `module` test is strict by its goal and takes no
prefix; `raw`, which forbids any source modification, never co-occurs with `onlyStrict` —
a test declaring both is refused rather than graded, so the runner never modifies a raw
source.

**Annex B is the one declared exclusion.** The Annex B grammar — HTML-like comments,
`for (var x = 1 in o)`, the legacy `f() = g()` assignment target, block-level function
hoisting — is the web-browser-host layer, and the spec makes it optional for every
other host: "The ECMAScript language syntax and semantics defined in this annex are
required when the ECMAScript host is a web browser. The content of this annex is
normative but optional if the ECMAScript host is not a web browser" (ecma262, Annex B
preamble). **tsv is not a web browser host.** It implements the core grammar in both
its readings and none of the Annex B extensions, so the `noStrict` tests under
`test/annexB/` measure a declared non-goal and are skipped rather than counted as
failures. The skip is keyed on the flag **and** the subtree: the other files under
`test/annexB/` are mostly runtime library tests, plus Annex B semantics tests over core
syntax, and they grade as ordinary tests (bar the HTML-like-comment ones, runtime
negatives skipped ahead of this arm). Nothing outside `test/annexB/` is skipped for strictness — a sloppy
`with`, a legacy octal literal, a legacy string escape are all core grammar, and tsv
grades them in the mode the test declares.

**Strictness and the *goal* symbol are orthogonal axes** (ECMAScript §11.2.2), with one
coupling: a parse runs against either `Goal::Module` or `Goal::Script`; Module code is
strict by definition, while Script code carries whatever strictness its own source text
declares. tsv exposes the goal as `tsv_ts::JsonOptions::goal` / `FormatOptions::goal` (and
`tsv parse|format --source-type script|module`), defaulting to **`Module`** — correct for
Svelte `<script>` and ~all real TS. The goal toggles only the four goal-specific
constructs:

| construct | `Module` | `Script` |
| --- | --- | --- |
| `await` as identifier / binding / label / class name / param | reserved | **identifier** (`[~Await]`) |
| top-level `await` — an *expression*, or a `for await` loop | allowed | error |
| `import.meta` | allowed | error |
| top-level `import` / `export` *declarations* | allowed | error |

(Dynamic `import(...)` is valid under both.) `sourceType` in the public AST follows
the goal.

**The runner grades each test at its declared goal**: a `module`-flagged test as
`Module`, everything else as a `Script`. So the `await`-as-identifier tests
(valid only in a Script) parse correctly — making tsv **more spec-correct than acorn-as-module**, which is
module-only. This is a deliberate, spec-grounded divergence from the drop-in oracle's
*module-mode* behavior, not a bug. The context tracking is a single `[Await]` flag
saved/restored at every function-like scope boundary (async → `[+Await]`, non-async
→ `[~Await]`, class static block → `[+Await]`); a side effect is that `await` as an
*expression* in a non-async function is correctly rejected in module code too.

### Where the parser reads strictness

Module code is always strict (ecma262 sec-strict-mode-code); Script code is strict **iff** its directive prologue holds a `"use strict"`, as is any function body, class, or nested scope that inherits or declares it. Every **parse** entry point but the explicit `Goal::Script` parses a module, so the everyday answer is *strict* (a Svelte `<script>`, a `.ts` file). The format and strip entry points that name no goal (`format`, `tsv_ts::strip`, `--content` with no `--source-type`) read an unset goal as a *fallback* — Module first, Script only on failure — so they reach a sloppy script too ([below](#an-unset-goal-is-a-fallback)).

### The three rules that move with strictness

The strict-mode rules the parser enforces. The spec words each as a Static Semantics early error (only the informative Annex C restates the literal rules as disallowed productions); they reject rather than defer because tsc reports all three wherever it reads the file: its parser rejects the two literal rules (TS1121 / TS1489, TS1487 / TS1488), and its binder reports a strict `with` (TS1101) among the grammar errors it raises even in an unchecked JS file (acorn rejects all three too):

- the **leading-zero numeric literal** — `LegacyOctalIntegerLiteral` (`010`, base 8) and `NonOctalDecimalIntegerLiteral` (`08`) — lexed in every mode, rejected where the token becomes a node, once the enclosing code's strictness is settled;
- the **legacy string escape** — `LegacyOctalEscapeSequence` (`"\7"`, `"\101"`, `"\0"` followed by a decimal digit) and `NonOctalDecimalEscapeSequence` (`"\8"`, `"\9"`) — decoded in every mode, rejected at the same seam (where a string-literal token becomes a node). A bare `"\0"` is the NUL escape, legal everywhere. The rule reaches backwards too: a `"use strict"` directive re-grades the prologue literals ahead of it, so `function f() { "\7"; "use strict"; }` is a syntax error (ecma262 sec-literals-string-literals);
- the **`with` statement**, rejected at its keyword. `with` stays a `ReservedWord` in every mode (as an identifier, `with (a);` would read as a call), so only the STATEMENT moves, never the name channel.

The **untagged template**'s `NotEscapeSequence` rule is mode-independent and not one of these; tsv defers its decimal-digit forms (`` `\7` ``, `` `\08` ``) and rejects a malformed `\x` or `\u`.

### Annex B at both goals, and the one deferral

The web-compatibility grammar (HTML-like comments, labelled function declarations, `if (a) function f(){}` hoisting, `for (var x = 1 in o)`) is "normative but optional if the ECMAScript host is not a web browser" (ecma262 sec-web-compat); tsv, a formatter and parser rather than a browser host, takes that carve-out at both goals. So `if (a) function f(){}` rejects at both goals, as `if (a) const x = 1;` does: a single-statement body takes a `Statement`, which no declaration is, and the Annex B clause that admits a function there is the carve-out.

### The permissive parser

Strictness is one instance of a broader stance: **the parser is deliberately permissive and defers static-semantic early-errors** (the above, plus the TypeScript ambient-context rules — a `declare` member body, initializer, decorator, etc.) to the diagnostics layer, so the formatter keeps formatting everything well-formed. The **correctness oracle for what's actually an error is tsc**, not acorn-typescript (matched only for AST *shape*), but where ECMAScript defines the construct the **spec's own layering outranks tsc's in both directions** — a production (grammar parameters included) rejects, a Static Semantics early error defers — so `for ((q = a in b) => 1; ;)` parses (a parameter default is an `Initializer[+In]`) though tsc's parser reports `',' expected`. Prettier is the formatting reference only, never by itself an accept/reject signal. A few rejects stand on a floor (representability, faithful reprint); rows on the wrong side are known gaps, not exceptions (`get`/`set constructor` still rejects inline), and the exceptions are stated (a top-level `return` parses, the CommonJS exception). Full rule: [conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line); see also [crates/tsv_ts/CLAUDE.md §Architecture Position ("Sources of truth")](../crates/tsv_ts/CLAUDE.md#architecture-position) and [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections).

### The goal axis in the parser

The goal is a parse-time input (which grammar symbol the parse starts from) gating four constructs of its own; strictness is what the source text says. A parse runs against `tsv_ts::Goal::{Module, Script}` (`JsonOptions::goal`, CLI `--source-type script|module`), **defaulting to `Module`** (Svelte hard-wires it). At `Script` goal: `await` is an ordinary identifier (`[~Await]`, tracked via the parser's `in_await` flag, save/restored at every function-like scope), and top-level `import`/`export` declarations, `import.meta` and a top-level `for await` are syntax errors. A TypeScript namespace or module body keeps its `import`/`export` at either goal (tsc decides module-ness from top-level statements alone); dynamic `import(...)` stays valid, as does a TypeScript **import-equals** (`import x = A.B` / `import x = require('y')` is neither an `ImportDeclaration` nor a `ModuleItem` — why the gate fires on the shape, not the `import` keyword).

### An unset goal is a fallback

**`format` and the type strip read an *unset* goal as a fallback**: `tsv_ts::__private::parse_or_fallback` parses at `Module` and retries at `Script` only on failure — which is what reaches a legacy sloppy script through `tsv format <path>`, `tsv strip <file.ts>` and an editor's bare `format_typescript(source)` / `strip_typescript(source)`. A depth refusal (`ErrorKind::TooDeep`) is never retried: the limit is no verdict on the grammar, and a Script retry could succeed only by reading `await` as a name (`await <T>a` as `await < T > a`). When both fail: a Script retry that died on a **goal gate** (a top-level `import`/`export`, `import.meta` or top-level `for await`, marked at their sites by `Error::goal_gate`, or the operand a module reads after a top-level `await`, marked at the parse's exit) proves the file a module, and the Module error is reported wherever it sits; otherwise the error that reached **further** into the source wins, the Module one on a tie — a broken sloppy script's own typo rather than the `with` the retry admits (`tests/format_fallback_error_attribution.rs`). A path whose **extension** settles the goal names it instead: `.mjs`/`.mts` are ES modules whatever any config says, so there's no legacy script to retry for (`tsv_ts::Goal::from_extension`, applied by both `tsv` bins — for `strip`, `.mts` alone, since it refuses JS paths; it can only reject a module-invalid file, never change an output). `parse` keeps the Module default at every surface — the wire's `Program.sourceType` is a claim one settled grammar must produce. See [cli.md §Multi-File Formatting](./cli.md#multi-file-formatting).

## Differential Comparison (tsv vs oxc-parser)

The pass rate above is **un-baselined** — a positive failure could be a genuine
tsv parser gap, or a test even other parsers reject. To triage, the harness can
emit a **manifest** of tsv's graded subset and a Node consumer compares
each verdict against [oxc-parser](https://github.com/oxc-project/oxc):

```bash
# 1. Rust emits the manifest: one row per graded test (relative path, module
#    flag, strict flag, expected verdict, tsv verdict). Honors the same path
#    filters.
cargo run -p tsv_debug test262 --emit-manifest /tmp/t262.json

# 2. The consumer runs oxc-parser over the same files at each test's goal
#    (module-flagged → module, else script — mirroring tsv) and buckets the
#    agreement. Run from the repo root:
node benches/js/roots/test262_compare.ts --manifest /tmp/t262.json
```

**Why oxc-parser only (no biome).** test262 is a *parse*-conformance suite, and
oxc-parser is the alternative with a real, gradable accept/reject verdict
(`parseSync` + `errors`). Biome's `@biomejs/js-api` exposes **no parser** (only
format/lint), so it has no verdict to grade; it stays a *formatter* subject in
the bench, not here.

**One row per test, not per run.** A mode-unflagged test is graded twice by the
runner but carries **one** manifest row — its **sloppy** run, which the row's
`strict: false` names. The consumers parse once (the differential below, and
`benches/js/harvest_test262.ts`), so the row states which single parse they are
reproducing; the strict half of such a test lives in the runner's own verdict, not
in the manifest. `strict: true` therefore means exactly `module` or `onlyStrict`.

**Fairness — same subset, same goal, same source.** The consumer runs oxc over
*only* the tests tsv grades (the parse-phase, non-Annex-B subset), parsing
each at the **same goal tsv grades it at** (`module`-flagged →
`sourceType: 'module'`, else `'script'`) and from the **same source** — a row the
manifest marks `strict` at script goal is handed over with the harness's
`"use strict";` prefix, exactly as the runner grades it. Strictness is not carried
by the goal on either side: oxc's `'script'` is **sloppy** and so is tsv's
`Goal::Script`, and the source is what makes a row strict on both. The residual
caveat is Annex B: on a row that is neither `module` nor `strict`, both parsers read
a sloppy script, but tsv implements none of the Annex B grammar under any mode, so a
script using it shows up as a positive "tsv rejects, oxc accepts" candidate even
though it is a declared non-goal rather than a bug (the `noStrict` Annex B tests are
skipped before grading and never enter the manifest, so this reaches only an Annex B
construct spelled by a test outside `test/annexB/`). The two
actionable buckets:

- **positives where tsv rejects but oxc accepts** → tsv real-bug candidates (modulo
  the Annex B caveat above, which reaches only the rows that are neither
  `module` nor `strict`)
- **negatives where oxc rejects but tsv accepts** → tsv early-error gaps (the
  deferred-diagnostics map; tsv under-enforces early errors by design)

The consumer prints a same-subset pass-rate baseline (`tsv X% vs oxc Y%`) plus
the bucket counts to stderr, and the full per-bucket path lists as JSON to
stdout. It's an **on-demand diagnostic** (not committed, not a CI gate) — its
numbers move with the pinned oxc version.

## Dependencies

No new crate dependencies — frontmatter parsing uses string operations, not a regex crate.

## Notes

- test262 is pure ECMAScript, not TypeScript - TS-specific syntax coverage comes from our fixtures
- The tests are read as JS (`Dialect::Js`), where a `<` in an expression opens no type argument list; read as TypeScript, `f(a < b, c > (d))` is another program
- Use `cargo run -p tsv_debug test262 <filter>` to focus on specific test categories
