# Fixture Validation and Patterns Guide

> Validation rules, pattern selection, troubleshooting, and divergence patterns.
> For step-by-step workflow, see ./fixture_workflow.md.
> For naming conventions, see ./fixture_naming.md.
> For divergence catalogs, see ./conformance_prettier.md (its §Catalogs table indexes the
> per-language catalogs) and ./conformance_svelte.md.

**Terminology**: the three prettier-stable-form kinds (`prettier_variant_*` / `variant_*` / `divergent_variant_*`) are defined once, in [fixture_naming.md](./fixture_naming.md)'s Terminology note.

## Quick Start

- **Create a fixture** — `cargo run -p tsv_debug fixture_init <dir> --content '<code>'` or `--stdin`
- **Validate fixtures** — `npm run fixtures:validate -- [pattern]`
- **Update expected.json** — `npm run fixtures:update:parsed -- [pattern]`
- **Compare with prettier** — `cargo run -p tsv_debug compare <file>`
- **Test fails?** — See [Troubleshooting](#troubleshooting)
- **Variant doesn't normalize?** — See [Prettier Variant Discovery](#unformatted-variant-doesnt-normalize-prettier-variant-discovery)
- **Fixture design (pre-impl)** — `npm run fixtures:validate -- --prettier-only <pattern>` — see [fixture_workflow.md](./fixture_workflow.md#tdd-steps)

---

## Input File Types

**Most fixtures use `input.svelte`** — it tests code embedded in Svelte's `<script>` or `<style>` context, the primary use case.

**Use `input.ts` only when a feature genuinely can't be tested in `.svelte`** — two cases:

- **Byte-0 file-level features** — hashbang (`#!/usr/bin/env node`), BOM — must be the first byte, before any `<script>` tag
- **Context-dependent formatting** — constructs prettier formats _differently_ standalone vs. embedded (tsv itself is context-free). Known case: arrow/standalone type parameters (`<T>` in TS, `<T,>` in Svelte — the trailing comma disambiguates from JSX/template syntax). Test the pure-TS form in `.ts`. JSDoc casts are **not** a member: they format identically in `.ts` and `<script lang="ts">` (tsv preserves; prettier's typescript parser strips), so a cast fixture is kept `.ts` *intentionally* (see the `INTENTIONAL_TS` note below), not out of necessity.

> **TS-only _syntax_ is NOT one of these.** `import x = require(...)`, `export = value`, type
> annotations, decorators, `declare`, etc. parse and format **identically** inside `<script lang="ts">`
> (Svelte wraps the same acorn-typescript parser), so they use `input.svelte`. When unsure, write
> `.svelte` with `lang="ts"` and confirm it parses via `canonical_parse`.
>
> **Don't guess from the directory name — verify.** `npm run fixtures:ts-audit` (or
> `cargo run -p tsv_debug ts_fixture_audit [pattern]`) embeds **every** `.ts` file in a fixture (input
> _and_ variants) in `<script lang="ts">` and reports whether it's _necessary_ as `.ts` (byte-0
> feature, Svelte-parse failure, or formats-differently — checked against both tsv and prettier) or
> _convertible_. Variants matter: a paren divergence can live in an
> `unformatted_*_parens.ts`, not `input.ts`, so an input-only check gives false "convertible"s.
> Caveat: _convertible_ means only that **formatting** is identical in both contexts — a screen, not
> a mandate: a fixture may be `.ts` on purpose to cover the standalone `tsv_ts`/acorn path (whose
> `expected.json` pins a different AST than Svelte's). Those are listed in the audit's
> `INTENTIONAL_TS` allowlist and reported as _intentional_, so _convertible_ names only fixtures
> genuinely free to move (e.g. `typescript/syntax/comments/jsdoc_type_cast_ts_prettier_divergence` is the
> standalone-TS proof that the JSDoc-cast paren divergence holds in TS contexts). Add an entry there
> when a fixture's `.ts`-ness is load-bearing.

**Use `input.css` only for file-level CSS features** that require byte 0 (BOM handling).

**Use `input.svelte.ts` for Svelte rune modules** (`.svelte.ts` / `.svelte.js` files): rune syntax — `$state`, `$derived`, `$effect`, `$inspect`.

#### Why `.svelte` is the Default (Canonical Source)

**For TypeScript:** Svelte's parser wraps `@sveltejs/acorn-typescript`, so `input.svelte` and `input.ts` validate against the same canonical reference — but `.svelte` tests the real use case (embedded TypeScript) through the full `tsv_svelte` formatter path.

**For CSS:** Both paths use Svelte's `parseCss` as the canonical parser — but `.svelte` tests the real use case (CSS embedded in `<style>`) through the prettier-svelte plugin, as Svelte projects use it.

Each input type — canonical parser source — prettier validation:

- `.svelte` (TypeScript) — Svelte → acorn-typescript — prettier-svelte plugin
- `.ts` — acorn-typescript directly — prettier TypeScript parser
- `.svelte.ts` — acorn-typescript — prettier-svelte plugin
- `.svelte` (CSS) — Svelte's `parseCss` — prettier-svelte plugin
- `.css` — Svelte's `parseCss` — prettier CSS parser

**Bottom line:** Use `.svelte` unless the feature genuinely can't be tested in a Svelte context (the two cases above).

#### Standalone Fixture Differences

**TypeScript (`input.ts`):**

- Uses acorn+typescript parser for `expected.json`
- Validates formatting with prettier's TypeScript parser (not the prettier-svelte plugin) — F2/F3/F4 and the prettier-side N rules all run
- Variant files use `.ts` extension (`unformatted_*.ts`)

```
tests/fixtures/typescript/syntax/comments/hashbang/
├── input.ts              # #!/usr/bin/env node\nconsole.log("hello");
└── expected.json         # From acorn+typescript parser
```

**CSS (`input.css`):**

- Uses Svelte's `parseCss` for `expected.json` (external canonical source)
- Validates formatting with prettier's CSS parser (not the prettier-svelte plugin) — F2/F3/F4 and the prettier-side N rules all run
- Variant files use `.css` extension (`unformatted_*.css`)

```
tests/fixtures/css/tokens/whitespace/bom_prettier_divergence/
├── input.css               # Standalone CSS source
├── expected.json           # From Svelte's parseCss
├── prettier_variant_bom.css # Prettier's stable variant (variants use .css extension)
└── README.md
```

**Fixture minimalism**: Consolidate related patterns into one fixture (3-6 cases). One CSS rule for value tests, multiple rules only for selector/cascade interactions. See ./fixture_naming.md for full conventions.

**When to consolidate** into one fixture:

- Testing variations of the same syntax (e.g., parameter styles, expression types)
- Examples are short and self-documenting
- All examples should normalize/format the same way

**When to keep separate** fixtures:

- Distinct features needing isolated validation
- Examples require different `expected.json` or `output_prettier.svelte`
- Error/edge cases that need dedicated README

### When to Use Divergence Patterns

> **Quick reference:** See [Decision Framework](#decision-framework) for when to adopt prettier vs diverge.

Use `expected_ours.json + expected_svelte.json` or `output_prettier.svelte` ONLY for:

✅ **Permanent, intentional differences:**

- Spec compliance (tsv follows spec, Svelte has documented quirk)
- Intentional improvements (tsv normalizes better than Prettier)
- Documented compatibility trade-offs (see ./conformance_svelte.md)

❌ **NOT for:**

- "tsv has a bug but hasn't fixed it yet"
- "This feature isn't implemented"
- "tsv wants to do this but it's TODO"

#### README.md Files: When to Create

- ✅ **Required**: `*_prettier_divergence` fixtures (documents the quirk/divergence)
- ✅ **Optional**: Complex features needing non-obvious explanation
- ❌ **Never**: Standard fixtures (code should be self-documenting)
- ❌ **Never**: Bug reports, TODOs, or "not implemented yet"

**Valid README content:**

- Why tsv intentionally differs from Svelte/Prettier (permanent design decision)
- Spec references explaining correct behavior
- Edge case explanations (when fixture alone isn't self-documenting)
- Trade-offs in compatibility (intentional choices)

**Length guideline:** Keep READMEs under 50 lines. Move detailed analysis to ./conformance_svelte.md (./conformance_svelte_ts.md for the TypeScript parser) or the language's `conformance_prettier*.md` catalog.

**Back-link to the catalog:** End divergence READMEs with
`See [conformance_prettier_<lang>.md](../../../../../../docs/conformance_prettier_<lang>.md) §<section>.`
(the catalog holding the section — `_css` / `_svelte` / `_ts` / `_ts_comments` / `_ignore`,
or the frame `conformance_prettier.md` itself for a §Comment Position Philosophy /
§Print Width Philosophy / §Authored breaks / §Uniform Forced-Continuation Indent claim)
(adjust the `../` depth; name the specific catalog row in parens when the
section is long, e.g. ``§Comment relocation (`new` to `(`)``). The
conformance doc links forward to every divergence fixture; the back-link
closes the loop (`npm run conformance:audit` gates it).

---

### The `_ours` Naming Convention

The `_ours` suffix means "validated against our implementation only, not external tools":

- **`expected_ours.json`** — our parser's AST (paired with `expected_svelte.json` for the canonical AST)
- **`unformatted_ours_*.*`** — normalizes to input with our formatter only, NOT prettier (only in `_prettier_divergence` dirs)

**When to use:** when testing ONLY our implementation (the external tool has quirks/bugs preventing meaningful comparison) — `_ours` = "only tsv cares about this", in parser and formatter testing alike. **When NOT to use:** when both our tool and the external tool should agree — use standard names (`expected.json`, `unformatted_*.*`).

---

## Pattern Selection

### Choosing Fixture Patterns

#### Core Invariant

**Input file ALWAYS formats to itself (idempotent)**

The one deliberate opt-out: a `tsv_rejects.txt` fixture, whose input tsv *rejects* (the canonical parser accepts it), so F1 doesn't apply at all (see F7/S20).

Which form the input holds: in a plain fixture, **prettier's** output (F3), even while our formatter does not match it yet; in a `_prettier_divergence` fixture, **tsv's** form, with prettier's recorded in `output_prettier.*` or a variant file beside it (none, where `prettier_rejects.txt` or `prettier_nonconvergent.txt` says prettier has no form).

**If the formatter doesn't implement a feature yet:**

- ❌ **DON'T** create input with our formatter's buggy/incomplete output
- ❌ **DON'T** add `output_prettier.svelte` to document "what prettier does"
- ❌ **DON'T** add README explaining "future work" or "not implemented yet"
- ✅ **DO** create input with prettier's output (the correct target behavior)
- ✅ **DO** let the test fail - failing tests reveal bugs and track what needs fixing
- ✅ **DO** fix the formatter to make the test pass

#### Decision Trees

**Parser patterns:**

```
Need to test parser?
├─ Our parser matches the canonical parser → use expected.json (default)
├─ Intentional AST difference (both parsers accept) → use expected_ours.json + expected_svelte.json
├─ The canonical parser REJECTS but tsv accepts (a tsv over-acceptance) → the same pair, with
│    expected_svelte.json = {"error": "failed to parse"} (see below)
├─ tsv REJECTS but the canonical parser ACCEPTS (a tsv over-rejection) → tsv_rejects.txt + expected_svelte.json (F7/S20)
└─ The parse fact lives only in a form the input can't hold (a leading BOM with nothing
     load-bearing behind it — the format side strips it, so F1 forbids it in input.*) → pin
     a VARIANT: expected_<stem>.json beside <stem><ext> (P4/S24)
```

**Formatter patterns:**

```
Does prettier format input.svelte differently?
├─ NO  → Regular fixture (both formatters agree)
│  └─> input.svelte + unformatted_*.svelte
│
└─ YES → DIVERGENCE exists!
   ├─ Step 1: Add _prettier_divergence suffix to directory name
   └─ Step 2: Does prettier have multiple stable outputs?
      ├─ NO  → Simple divergence
      │  └─> input.svelte + output_prettier.svelte + unformatted_ours_*.svelte
      │
      ├─ YES, ours normalizes to input → Quirky divergence
      │  └─> input.svelte + prettier_variant_*.svelte + unformatted_ours_*.svelte
      │      (+ optional output_prettier.svelte when prettier's primary output differs from all quirks)
      │
      ├─ YES, ours also keeps stable → Dual-stable divergence
      │  └─> input.svelte + variant_*.svelte + unformatted_ours_*.svelte
      │      (+ optional output_prettier.svelte when prettier's primary output differs from all stables)
      │
      └─ YES, ours rewrites to a THIRD stable form → Divergent-variant
         └─> input.svelte + divergent_variant_*.svelte + unformatted_ours_*.svelte
             (+ optional output_prettier.svelte when prettier's primary output differs)

Special case: prettier NEVER converges (every pass changes the output — no fixed point)
   └─> input.* + prettier_nonconvergent.txt + README.md, no prettier-claim files (F5/S18)

Special case: prettier THROWS on the input (parse rejection or printer crash — no oracle)
   └─> input.* + prettier_rejects.txt + README.md, no prettier-claim files (F6/S19)

Special case: tsv REJECTS the input but the canonical parser ACCEPTS it (a tsv over-rejection)
   └─> input.* + tsv_rejects.txt + expected_svelte.json + README.md, no tsv-side expected/format files (F7/S20)

Note: in _prettier_divergence dirs, use unformatted_ours_*.svelte when only our formatter
normalizes to input; plain unformatted_*.svelte is allowed (and N3-validated) when the dir
has no output_prettier.* and prettier also normalizes the variant to input
Tip: Use `npm run fixtures:audit -- <pattern>` to classify novel prettier outputs
```

#### Pattern Usage Summary

- `expected.json` — Default - our parser matches the canonical parser
- `expected_ours.json` + `expected_svelte.json` — **Intentional, permanent** parser differences (NOT implementation gaps)
- `output_prettier.svelte` — **Intentional, permanent** formatter differences (**NEVER** "not implemented" - that's a bug to fix!)
  - ⚠️ **It must also be a tsv fixed point** — not an F/S rule of this validator (which grades it by F2 alone: it IS prettier's output of `input`), but `npm run authoring:audit` scans every fixture `.svelte` and fails a **base-non-idempotent** file, so a `_prettier_divergence` whose prettier form tsv rewrites passes `fixtures:validate` and fails `npm run check` several gates later. It bites when prettier's form is *mangled* rather than merely different — tsv often re-mangles it. Choose the case so prettier's own output is stable on both sides; see [audits.md §Authoring-Independence Audit](./audits.md#authoring-independence-audit-authoringaudit)
- `prettier_variant_*.svelte` — Prettier-stable, our formatter normalizes to input
- `variant_*.svelte` — Both formatters keep stable, NOT normalized to input
- `divergent_variant_*.svelte` — Prettier-stable, our formatter rewrites to a distinct third stable form (neither input nor the variant itself)
- `prettier_intermediate_*.svelte` — Prettier's unstable first-pass output (from `unformatted_ours_*`, converges to input)
- `prettier_intermediate_to_variant_*.svelte` — Prettier's unstable first-pass output (from `unformatted_ours_*`, converges to a `variant_*`/`prettier_variant_*`)
- `prettier_intermediate_to_divergent_variant_*.svelte` — Prettier's unstable first-pass output (from `unformatted_ours_*`, converges to a `divergent_variant_*` — the target N7/N7b can't accept; see N7c)
- `audit_signature.txt` — Pins prettier's multi-pass chain from `output_prettier.*` to fixed point (auto-generated; see F4)
- `audit_signature_<suffix>.txt` — Pins prettier's chain from `unformatted_ours_<suffix>.*` to fixed point; the marker of **last resort**, written only where no single-form marker can express the output (auto-generated; see N12)
- `prettier_nonconvergent.txt` — Prettier never reaches a fixed point on input (no oracle exists); claim live-verified (see F5/S18)
- `prettier_rejects.txt` — Prettier throws on the input (parse rejection or printer crash; no oracle exists); the file's trimmed content is the expected-error substring, claim live-verified (see F6/S19)
- `tsv_rejects.txt` — tsv over-rejects an input the canonical parser accepts (a tsv-rejects/canonical-accepts divergence the fixture path can otherwise not express); the file's trimmed content is the expected tsv-error substring, `expected_svelte.json` holds the canonical AST, claim live-verified (see F7/S20)
- `goal` — Parse-goal marker for a standalone-script fixture (content `script`, written by `fixture_init --goal script`): `input.ts` parses as a **Script** (`tsv_ts::Goal::Script`), not the default Module, on both tsv's side and the acorn `expected.json` oracle — `await` is an ordinary identifier, `import`/`export`/`import.meta` are syntax errors, and the code is sloppy unless its own `"use strict"` prologue makes it strict (so `with`, `010` and `'\7'` parse). Content must be exactly `script` or `module` — any other spelling is rejected, else the reader would silently grade it at Module. Valid only on `.ts`/`.svelte.ts` fixtures (Svelte `<script>` hard-wires Module; CSS has no goal) — rejected anywhere else (S23); in-tree examples: `typescript/script_goal/*`
- `unformatted_*.svelte` — Normalization tests - both formatters normalize to `input.svelte`
- `unformatted_ours_*.svelte` — Normalization tests - only our formatter normalizes to `input.svelte`
- `unformatted_prettier_*.svelte` — Normalization tests - prettier normalizes to `output_prettier.svelte`
- `input_invalid_*` — Invalid syntax that must fail to parse (test rejection)

#### Example: Hug mode formatting

```
fixture/
├── input.svelte               # <Comp\n\t><div>a</div></Comp\n>  (hug mode - canonical)
├── expected.json              # AST from hug mode input
└── unformatted_compact.svelte # <Comp><div>a</div></Comp>  (normalizes to input)
```

#### Example: Section ordering

```
ordering/
├── input.svelte                                    # Correct order (canonical)
├── expected.json                                   # AST with correct order
├── unformatted_1_instance_module_style.svelte      # Wrong order (normalizes)
├── unformatted_2_instance_style_module.svelte      # Wrong order (normalizes)
└── ... (more unformatted variants)
```

In each example `input.svelte` is the canonical form the variants normalize to.

---

## Validation Rules

### Fixture Validation (Automatic)

`npm run fixtures:validate` validates fixture correctness.

### All Validation Rules

**Discovery validations (W)** - Directory hierarchy checks (during walk):

- **W1**: Each directory must have EXACTLY ONE of: subdirectories OR an input file
  - Directories with an input file (and no subdirs) are **fixtures** (leaf nodes)
  - Directories with subdirectories (and no input file) are **containers** (intermediate nodes)
  - A directory cannot have both (mixed)
  - A directory cannot have neither (orphan)
  - A container holds no files but an optional README.md — a fixture file left beside the subdirectories belongs to no fixture, so nothing would grade it

**Structural validations (S)** - File structure checks:

1. **S1**: Input file exists (`input.svelte`, `input.ts`, `input.css`, or `input.svelte.ts`)
2. **S2**: `expected.json` OR (`expected_ours.json` + `expected_svelte.json`) exists — the pair travels together, either both or neither (or, for a `tsv_rejects.txt` fixture, `expected_svelte.json` alone — the canonical AST, tsv having none; S20)
3. **S3**: `expected.json` cannot coexist with `expected_*.json` files
4. **S4**: `unformatted_*` differs from the input file (the structural ID of C1 below)
5. **S5**: `prettier_variant_*` differs from the input file (C3 below)
6. **S6**: `output_prettier.*` differs from the input file (C2 below)
7. **S7**: `unformatted_ours_*` differs from the input file
   - (Variants must share the input's extension — a variant file with a different extension isn't recognized as a variant and fails validation as an unknown file; `.svelte` stays the preferred input type. See [fixture_naming.md §Extension Matching](./fixture_naming.md#extension-matching))
8. **S8**: Directory name ends with `_prettier_divergence` when ANY of these exist:
   - `output_prettier.*` (prettier formats input differently), OR
   - `prettier_variant_*.*` files (prettier has quirks), OR
   - `variant_*.*` files (dual-stable forms), OR
   - `divergent_variant_*.*` files (divergent-variant forms), OR
   - `unformatted_ours_*.*` files (testing our formatter only), OR
   - `unformatted_prettier_*.*` files (prettier's normalization to `output_prettier.*`), OR
   - `prettier_intermediate_*.*`, `prettier_intermediate_to_variant_*.*`, or `prettier_intermediate_to_divergent_variant_*.*` files (multi-pass convergence), OR
   - `prettier_nonconvergent.txt` (prettier never reaches a fixed point), OR
   - `prettier_rejects.txt` (prettier throws on the input)
9. **S8-rev**: `_prettier_divergence` directories MUST document the divergence with one of:
   - `output_prettier.*` (shows what prettier produces), OR
   - `prettier_variant_*.*` files (shows prettier's stable variants), OR
   - `variant_*.*` files (shows dual-stable forms), OR
   - `divergent_variant_*.*` files (shows divergent-variant forms), OR
   - `unformatted_ours_*.*` + README.md (for normalization divergence), OR
   - `prettier_nonconvergent.txt` + README.md (prettier has no fixed point — see F5), OR
   - `prettier_rejects.txt` + README.md (prettier throws on the input — see F6)
10. **S9**: `_prettier_divergence` directories with `output_prettier.*` CANNOT have `unformatted_*.*` files (use `unformatted_prettier_*` or `unformatted_ours_*`). Without `output_prettier.*`, input is prettier-stable (F3), so `unformatted_*` is allowed and N3 validates it — a `prettier_variant_*`-style divergence dir can still hold variants both formatters normalize to input
11. **S10**: `prettier_variant_*.*` files MUST be in `_prettier_divergence` directories (enforced by S8)
12. **S11**: `unformatted_ours_*.*` files MUST be in `_prettier_divergence` directories (enforced by S8)
13. **S12**: `_svelte_divergence` or `_svelte_prettier_divergence` suffix required when `expected_ours.json`/`expected_svelte.json` exist
14. **S13–S17**: the svelte-divergence-dir counterparts — a `_svelte_divergence` dir must have BOTH `expected_ours.json` AND `expected_svelte.json` (S13; except `tsv_rejects.txt` fixtures, S20), those two files may ONLY appear in svelte-divergence dirs (S14/S15), such a dir cannot carry `expected.json` (S16), and the two ASTs must actually differ, as values — two files that differ only in key order, or only in the oracle's module dialect, are no divergence (S17)
15. **S18**: `prettier_nonconvergent.txt` CANNOT coexist with prettier-claim files (`output_prettier.*`, `unformatted_*`, `unformatted_prettier_*`, `prettier_variant_*`, `variant_*`, `divergent_variant_*`, `prettier_intermediate_*`) — prettier has no fixed point, so no prettier-anchored claim is expressible. `unformatted_ours_*` stays allowed (it claims only our formatter's normalization)
16. **S19**: `prettier_rejects.txt` follows the same claim-file rules as S18 (prettier throws, so no prettier-anchored claim is expressible; `unformatted_ours_*` stays allowed) AND is mutually exclusive with `prettier_nonconvergent.txt` (prettier either throws or oscillates, never both). Both markers also exclude `audit_signature_<suffix>.txt` — a pinned chain is a prettier-anchored claim
17. **S20**: `tsv_rejects.txt` (tsv over-rejects an input the canonical parser accepts) requires the `_svelte_divergence` suffix + a README + `expected_svelte.json` (the canonical AST); FORBIDS `expected.json` / `expected_ours.json` (tsv emits no AST); and is mutually exclusive with every format-claim file, `input_invalid_*`, and the prettier no-oracle markers (`prettier_rejects.txt` / `prettier_nonconvergent.txt`). An `expected_svelte.json` holding the parse-failure marker is rejected (the canonical parser must *accept* — else convert to `input_invalid_*`)
18. **S21**: `audit_signature_<suffix>.txt` requires its same-suffix `unformatted_ours_<suffix>.*` source — the chain it pins is anchored there, so an orphan pins nothing (`fixtures:update:formatted` deletes orphans)
19. **S22**: no two `prettier_intermediate*_*.*` files may hold identical content. Each pins ONE unstable prettier form, so a byte-copy under a second suffix pins one chain twice while the file count reads as two distinct chains. Two `unformatted_ours_*` sources whose first passes coincide share the ONE file that records the form — the sharing is what N10 reads (see N7's note below), and `fixtures:update:formatted` writes it that way, keeping the first suffix's file and removing the later one's. To split them instead, give one source an authoring prettier's first pass answers differently, or fold the two into one variant
20. **S23**: the `goal` marker is only valid on a `.ts` / `.svelte.ts` fixture. Only the TypeScript-family parse arms read it — Svelte `<script>` hard-wires Module and CSS has no goal — so a marker beside a `.svelte`/`.css` input is inert while reading as a claim the fixture is graded at Script
21. **S24**: an `expected_<stem>.json` variant parse pin requires its sibling `<stem><ext>` variant — the file whose canonical AST it holds (P4) — and that sibling cannot be an `input_invalid_*` file, whose claim is that neither parser produces an AST. `expected_ours.json` / `expected_svelte.json` are not pins (their stems are reserved)

Per-input-type parser/formatter oracles and variant extensions: see
[Standalone Fixture Differences](#standalone-fixture-differences) above (`input.svelte.ts`
uses acorn+typescript for `expected.json` — runes are just function calls — and
prettier-svelte for formatting; variants use `.svelte.ts`).

**Content validations (C)** - Meaningful test data:

- **C1**: `unformatted_*` differs from input file
- **C2**: `output_prettier.*` differs from input (if exists)
- **C3**: `prettier_variant_*.*` differs from input
- **C3b**: `variant_*.*` differs from input and from all `prettier_variant_*.*` files
- **C3c**: `divergent_variant_*.*` differs from input and from all `prettier_variant_*.*` and `variant_*.*` files
- **C4**: No duplicate `unformatted_*` within same fixture
- **C5**: No duplicate `prettier_variant_*.*` within same fixture
- **C5b**: No duplicate `variant_*.*` within same fixture
- **C5c**: No duplicate `divergent_variant_*.*` within same fixture
- **C6**: No duplicate input files across fixtures (gating; checked only on an unfiltered run)

**Documentation validations (D)**:

- **D1**: README.md required when divergence artifacts exist (`expected_ours.json`+`expected_svelte.json`, `output_prettier.*`, `prettier_variant_*`, `variant_*`, `divergent_variant_*`, any `prettier_intermediate_*` kind — including `prettier_intermediate_to_variant_*` / `prettier_intermediate_to_divergent_variant_*` — or a no-oracle marker: `prettier_nonconvergent.txt`, `prettier_rejects.txt`, `tsv_rejects.txt`); optional extra documentation for other complex fixtures

**Parser validations (P)** - Expected ASTs match parser outputs:

- **P1**: `expected.json` matches the canonical parser's output with every `loc` and `name_loc` removed (fixtures pin the span-only wire; `loc` is graded by `npm run check:loc` and `corpus:compare:parse`) — Svelte's parser for `.svelte`, acorn-typescript at the fixture's goal for `.ts` / `.svelte.ts`, Svelte's `parseCss` for `.css`. The canonical parser must accept the input; a rejection fails P1. A sidecar failure (the parser never answered) is reported as an error and grades neither P1 nor P3
- **P2**: `expected_ours.json` matches our parser output byte for byte (divergence fixtures)
- **P2b**: our parser output (the writer's wire JSON, tab-indented by the CLI's `--pretty` re-indenter, and read back unbounded when the bytes differ) matches `expected.json` in every key, value and key presence, key order aside and the oracle's module dialect read as tsv's one import/export shape ([conformance_svelte.md §Module dialect](./conformance_svelte.md#module-dialect)) — the gate on the emission path (non-divergence fixtures)
- **P3**: `expected_svelte.json` matches the same canonical parser, for every input type: it holds the canonical AST, or `{"error": "failed to parse"}` exactly when the canonical parser rejects the input — the marker on an input the parser accepts fails, and so does an AST on one it rejects. A sidecar failure is an error, never read as a rejection
- **P4**: a **variant parse pin** — `expected_<stem>.json` beside a variant `<stem><ext>` — makes P1 + P2b about that variant: it must hold the canonical parser's AST of the variant (regenerated by `fixtures:update:parsed`; a canonical rejection fails it, since it holds an AST and never the marker), and our parse of the variant must reproduce it as P2b grades the input, key order aside. It exists for a parse fact no `input.*` can carry, because tsv's formatter always removes it, so such an input is never its own fixed point (F1): a leading BOM with nothing load-bearing behind it, which the format side strips; or a newline inside a region the canonical parser overwrites — Svelte's `_ as ` annotation window, the four UTF-16 code units before a block binding's `:` (`{#each xs as⏎éé: T}`), which tsv's formatter always joins up (prettier does not always: it keeps `{@const a1⏎: T = expr}` as written, pinned by [const_annotation_verbatim](../tests/fixtures/svelte/tags/const/const_annotation_verbatim_prettier_divergence/)) — [svelte/blocks/binding_annotation_multibyte](../tests/fixtures/svelte/blocks/binding_annotation_multibyte/); or a token the format side drops where the canonical parser's span takes it — the `;` after `export default @dec class Foo {}`, which ends acorn's export statement and which tsv's span takes too, though the formatter prints none — [after_export_default](../tests/fixtures/typescript/typescript_specific/decorators/after_export_default/). (A BOM ahead of a content U+FEFF is written back, so it is its own fixed point and an `input.*` can hold it — see [conformance_prettier.md §Whitespace: BOM Handling](./conformance_prettier.md#whitespace-bom-handling).) The pin makes the non-divergence claim only; a variant tsv parses differently from the canonical parser has no pin shape. Opt-in per variant — create one by adding an empty `expected_<stem>.json` and running `npm run fixtures:update:parsed -- <pattern>`, which fills it (S24 requires the variant)

P2/P2b compare the span-only JSON writer (`convert_ast_json_bytes`, the wire the CLI and
`tsv_ffi` emit) against `expected.json`, which P1/P3 pin to the canonical parsers (`loc`/`name_loc`
stripped). **P1, P2, P3 and P4's canonical side are byte-strict** on the tabbed
serialization (`preserve_order` keeps real key order on both sides): each compares a file
with the parser that wrote it, so any byte that moves is a stale file. **P2b and P4's tsv
side grade tsv's wire against the canonical parser's file and ignore key order** — a byte
mismatch passes when the two are equal as `Value`s — because the wire's key order is tsv's
own ([conformance_svelte.md §Key Order](./conformance_svelte.md#key-order)). What that
leaves ungraded, the one order per node type the AST schema table states and the canonical
relative order of the child-bearing keys, `npm run schema:audit` holds
([audits.md §Schema Audit](./audits.md#schema-audit-schemaaudit)). The multibyte and
`<script>`/template-comment fixtures make P2/P2b exercise the writer's fused byte→char offset
translation and island-scoped comment attach against the canonical oracle. The npm packages'
parse path, the writers' tape copies, is graded against this wire by `npm run check:tape`
([audits.md §Tape Gate](./audits.md#tape-gate-checktape)), not here. A bug shared by the writer and the fixture's own `expected.json` is
invisible here — the corpus-scale external oracle for that class is
`npm run corpus:compare:parse` (../benches/js/CLAUDE.md §Parse
Comparison), which deep-diffs the shipped wire against the canonical parsers
on real codebases.

**Formatter validations (F)** - Output correctness:

- **F1**: Input file formats to itself with our formatter (idempotency invariant)
- **F2**: `output_prettier.*` matches prettier's current output
- **F3**: `prettier(input)` equals `input` when no `output_prettier.*` exists (applies to ALL directories including `_prettier_divergence`)
- **F4**: `audit_signature.txt`, when present, byte-matches the live prettier chain from `output_prettier.*` to its fixed point. Pins multi-pass non-idempotent behavior so the audit doesn't flag it as novel, and catches pass-2+ drift that F2 alone (pass-1 only) would miss. **F4b**: when the file is absent, one extra prettier pass asserts the chain actually ENDS at `output_prettier.*` (`prettier(output_prettier) == output_prettier`) — otherwise the multi-pass chain is unpinned and validation fails (`FormatterUnpinnedPrettierChain`), so deleting the signature can't silently unmake the claim. A pass that *errors* is tolerated: prettier failing on its own output is a prettier bug the fixture's README documents, and no signature can represent a truncated chain. A matching chain in a file that is not byte-for-byte its canonical serialization (header, numbering, spacing) fails as `NotCanonical`
- **F5**: when `prettier_nonconvergent.txt` exists, F2/F3/F4 and the prettier-side N rules are replaced by a live check of the claim: `prettier(input) != input` AND `prettier²(input) != prettier(input)`. Prettier **throwing** on its own pass-1 output satisfies the second check outright — it cannot re-read where it landed, so no fixed point exists (a *pass-1* throw is a different fixture: `prettier_rejects.txt`). If prettier converges (either check fails), validation fails with a hint to delete the marker and re-document the divergence normally
- **F6**: when `prettier_rejects.txt` exists, F2/F3/F4 and the prettier-side N rules are replaced by a live check of the claim: `prettier(input)` must return an error whose message contains the marker's trimmed content (the position-stripped error substring). If prettier accepts the input (bug fixed) or throws a different message (bug morphed), validation fails with a hint to re-document or update the marker
- **F7**: when `tsv_rejects.txt` exists (tsv over-rejects an input the canonical parser accepts), the tsv-side parser/formatter phases (P2/P2b, F1, the ours-side normalization) *and* the entire prettier-formatter side are inexpressible — tsv produces no AST and the fixture makes no formatting claim — and are replaced by two live checks: (a) `tsv::parse(input)` must FAIL with a message containing the marker's trimmed substring (tsv accepts now → stale; a different message → the rejection moved); (b) the canonical parser must SUCCEED and its serialized AST equal `expected_svelte.json` (canonical rejects now → the divergence is dead, convert to `input_invalid_*`)

**Normalization validations (N)** - Variants normalize correctly:

⚠️ The N rules prove only that a variant **lands on** its target; none asks which
direction it travelled from, so a `_compact` that pads and a `_spaces` that strips both
pass here. That is a separate gate —
[audits.md §Variant Whitespace-Direction Audit](./audits.md#variant-whitespace-direction-audit-variantsaudit),
`npm run variants:audit`.

- **N1**: `prettier_variant_*.*`: `prettier(file) == file` (prettier idempotent, Rule 1)
- **N2**: `prettier_variant_*.*` normalizes to input with our formatter (Rule 2)
- **N3**: `unformatted_*.*` normalizes with prettier (runs wherever `unformatted_*` files are allowed — S9 restricts them to directories where input is prettier-stable)
- **N4**: `unformatted_*.*` normalizes to input with our formatter
- **N5**: `unformatted_ours_*.*` normalizes to input with our formatter (only in `_prettier_divergence` dirs)
- **N6**: `unformatted_ours_*.*`: `prettier(file) != input` (verifies prettier does NOT normalize to input — ensures the `_ours` designation is correct)
- **N7**: `prettier_intermediate_*.*` captures prettier's unstable first-pass output:
  - `prettier(unformatted_ours_X) == prettier_intermediate_X` (matches first-pass output)
  - `prettier(prettier_intermediate_X) != prettier_intermediate_X` (verifies it's unstable)
  - `prettier(prettier_intermediate_X) == input` (converges to stable form)
  - a suffix with no file of its own is pinned when its first-pass output equals a **verified sibling intermediate's** — two chains that coincide at pass 1 are one chain from there on, so the form is recorded once (S22 forbids the byte-copy). This holds across all three families below
- **N7b**: `prettier_intermediate_to_variant_*.*` captures prettier's unstable first-pass output when it converges to a documented variant instead of `input`:
  - `prettier(unformatted_ours_X) == prettier_intermediate_to_variant_X` (matches first-pass output)
  - `prettier(prettier_intermediate_to_variant_X) != prettier_intermediate_to_variant_X` (verifies it's unstable)
  - `prettier(prettier_intermediate_to_variant_X) ∈ {variant_*, prettier_variant_*}` (converges to a documented variant, not input)
- **N7c**: `prettier_intermediate_to_divergent_variant_*.*` captures prettier's unstable first-pass output when it converges to a documented `divergent_variant_*` — the target N7 (→ `input`) and N7b (→ `variant_*`/`prettier_variant_*`) can't accept, completing the intermediate-convergence family across all three prettier-stable-form kinds. Arises when prettier's unstable first pass on an `unformatted_ours_*` shell settles on a **prettier-stable form our formatter rewrites to a third form** (pinned by `typescript/types/union_single_member_head_line_comment_prettier_divergence`'s `prettier_intermediate_to_divergent_variant_pipe`):
  - `prettier(unformatted_ours_X) == prettier_intermediate_to_divergent_variant_X` (matches first-pass output)
  - `prettier(prettier_intermediate_to_divergent_variant_X) != prettier_intermediate_to_divergent_variant_X` (verifies it's unstable)
  - `prettier(prettier_intermediate_to_divergent_variant_X) ∈ {divergent_variant_*}` (converges to a documented divergent_variant, not input or a variant)
  - Requires at least one `divergent_variant_*` sibling (the convergence target). Auto-generated/updated/removed by `fixtures:update:formatted` (`ChainShape::UnstableConvergesToDivergentVariant`), like its N7/N7b siblings. `fixtures:audit` also *suggests* this marker during fixture design (a `Suggestion::PrettierIntermediateToDivergentVariant`, mirroring the N7b arm): when an `unformatted_ours_*` shell's prettier chain is unstable and converges to an existing `divergent_variant_*`, the audit names the marker to create instead of an `Investigate`.
- **N8**: `unformatted_prettier_*.*`: `prettier(file) == output_prettier.*` (prettier normalizes to its canonical output)
  - Requires `output_prettier.*` to exist
  - Tests that prettier normalizes these variants to prettier's stable output
- **N9**: `variant_*.*` dual-stable variant validation:
  - **N9a**: `prettier(file) == file` (prettier idempotent)
  - **N9b**: `ours(file) == file` (our formatter keeps it verbatim — true dual-stability, not merely reaching *a* fixed point)
  - **N9c**: `ours(file) != input` (must NOT normalize to input — else should be `prettier_variant_*`)
- **N11**: `divergent_variant_*.*` divergent-variant validation (prettier keeps `V`; ours rewrites `V` to a third stable form):
  - **N11a**: `prettier(file) == file` (prettier idempotent — prettier phase)
  - **N11b**: `ours(file) != input` (else should be `prettier_variant_*`)
  - **N11c**: `ours(file) != file` (else it's dual-stable — should be `variant_*`)
  - **N11d**: `ours(ours(file)) == ours(file)` (the rewritten third form is itself a fixed point)
- **N10**: Cross-path discovery — pin Prettier's output of every `unformatted_ours_*`:
  - After N7 and N12, unclaimed Prettier outputs from `unformatted_ours_*` (those not == input, not consumed by a `prettier_intermediate*_*`, and not pinned by an `audit_signature_<suffix>.txt`) are checked against the fixture's documented stable forms (`output_prettier.*`, `prettier_variant_*.*`, `variant_*.*`, `divergent_variant_*.*`)
  - **Blocking** when the fixture documents stable forms but the output matches none of them — `ValidationError::UndocumentedPrettierOutput`. This means Prettier drifted, or the target is undocumented; add/update a matching `variant_*`/`prettier_variant_*`/`divergent_variant_*` (or a `prettier_intermediate*_*` for multi-pass). This is what pins Prettier's _specific_ one-pass-stable output for a normalization divergence (the analogue of N8 for `output_prettier` and N7b for multi-pass convergence). `fixtures:update:formatted` keys on the same condition (`SingleFormPins::has_documented_forms`): a stable first pass it declines to pin in such a fixture is a **failure** naming the file to add (or the tsv bug, for a non-idempotent format), and an existing `audit_signature_<suffix>.txt` is kept rather than deleted, since removing it would fail this arm.
  - When the fixture documents the divergence by README alone (no `output_prettier`/`prettier_variant_*`/`variant_*`/`divergent_variant_*` files), the report splits by which pin the output REQUIRES — the mirror of `fixtures:update:formatted`'s `needs_chain_pin`, asked from the absence side:
    - **Blocking** (`UnpinnedPrettierChain`) when the output's only expressible pin is auto-generated and it is missing: prettier's output is not a fixed point (the chain continues past pass 1 — a `prettier_intermediate*_*` or `audit_signature_<suffix>.txt` is required), or it is a fixed point tsv cannot format (only `audit_signature_<suffix>.txt` can pin it). Without it, deleting such a pin would silently unmake the multi-pass claim with validation green
    - **Informational** for the rest. The NOTE **names the file to add** where a single-form marker could express the output — the `ours(V)` test that picks between `prettier_variant_*` / `variant_*` / `divergent_variant_*` is pure Rust and N10 has the bytes, so it runs there (these are deliberately left unpinned so `fixtures:audit` keeps suggesting the more informative marker). A tsv non-idempotency on the output (`OursNotIdempotent` — a tsv bug, which a pin would paper over) and a truncated chain (prettier errors on its own first pass — a prettier bug the README documents) also stay informational, with no suggested file
- **N12**: `audit_signature_<suffix>.txt` byte-matches prettier's live chain from `unformatted_ours_<suffix>.*` — the **marker of last resort**, auto-generated, for the outputs no single-form marker reaches:
  - Each `%%PASS=N%%` section is exactly `prettier^N(unformatted_ours_<suffix>.*)`, numbered from **1** (unlike F4's `audit_signature.txt`, which starts at pass 2 because F2 already pins its pass 1); the last section is the fixed point. Every pass is compared byte-exact, so prettier-version drift anywhere along the chain fails here; a matching chain in a file that is not its canonical serialization fails as `NotCanonical` (see the `audit_signature.txt` format notes under [Prettier Variant System](#prettier-variant-system))
  - Written only when **both** hold: prettier's first-pass output matches no documented form (when it lands on one, that hop is pinned by N10's own byte comparison and the rest of the chain by whatever it landed on — F4 for `output_prettier`, N1/N9a/N11a for a variant), **and** no single-form marker can express it — either a chain with two or more distinct intermediates (`prettier_intermediate*_*` pins exactly one unstable pass), or a stable first pass **tsv cannot format** (every variant marker asserts something about `ours(V)`, so all are unreachable). In a README-only fixture, a stable first pass tsv *can* format is left unpinned on purpose, so `fixtures:audit` keeps suggesting the more informative `prettier_variant_*` / `variant_*` / `divergent_variant_*`. In a fixture that documents a stable form, N10 rejects that output unpinned. There the updater writes no signature but fails, naming the marker to add (or the tsv bug), and keeps any existing signature (see N10)
  - Its suffixes are what N10 then treats as documented; a signature a single-form marker later covers fails as `VariantChainSignatureSuperseded`, and one whose source became a prettier fixed point fails as `Collapsed` (pin it as a `prettier_variant_*` / `variant_*` instead). A chain prettier now ERRORS partway along is neither — it fails as a walk failure naming the failing pass, and `fixtures:update:formatted` refuses to regenerate (deleting the signature would silently drop the claim). The signature's ABSENCE is policed by N10's blocking arm (as `audit_signature.txt`'s is by F4b), so deleting one fails validation instead of degrading the claim to a note

**Render-equivalence validations (R)** — a whitespace variant must *render* like input:

The N rules prove only that a variant *normalizes to* input (`ours(variant) == input`);
they never prove the variant is **render-equivalent** to input. So a formatter bug that
changes the rendered output *and* happens to land on input would pass N green — worst
where prettier deliberately disagrees with the normalization, leaving `ours` (the
formatter under test) as the sole witness: `unformatted_ours_*` (N6 makes prettier land
elsewhere) and `prettier_variant_*` (N1 makes prettier keep the variant). R closes that
hole for **Svelte templates** (`.svelte` only — `.svelte.ts`/`.ts`/`.css` have nothing
Svelte renders), independent of the formatter, over every file `ours` maps to input:
`unformatted_*`, `unformatted_ours_*`, and `prettier_variant_*` — plus, as R3, the one
rewrite that has no input baseline: ours mapping a `divergent_variant_*` to its third form.
(`variant_*` stays out entirely — ours keeps it byte-equal (N9), and an identity transform
cannot change a render. Neither free-standing kind is compared against `input`: nothing
forces a dual-stable or divergent form to mirror `input`'s case set the way byte-exact
normalization forces the three kinds above, so variant↔input is not a claim they make.)

- **R1 (compile arm, authoritative — GATES)**: `render_key(variant) == render_key(input)`,
  where the render key is `svelte compile --generate server` reduced to its browser-visible
  render (baked template text, `${…}` holed out, `<script>`/`<style>`/HTML comments stripped,
  whitespace collapsed with block-boundary whitespace dropped). Svelte bakes render-time
  whitespace trimming at compile time but leaves inter-node runs for the browser to collapse,
  so equal keys prove equal renders. A mismatch is `ValidationError::RenderEquivalenceMismatch`
  — the formatter changed the render while normalizing the variant (a real bug, or a
  mis-authored variant). Because the key is baked-template-only, a `<script>`/`<style>`
  reformatting that leaves the template unchanged shares a key.
- **R2 (fallback arm, ratcheted — GATES against an allow-list)**: `compile` runs the full semantic
  **analyzer**, which is far stricter than the parser, and synthetic parser/formatter fixtures
  routinely violate it — TS features needing a preprocessor, experimental `await`, an illegal
  default export, a `bind:` to an undeclared or non-assignable target, duplicate declarations,
  invalid node placement, CSS analysis errors. (A small share of variant-bearing fixtures; the analysis
  errors are unrelated to rendering, and `runes: false` does not avoid them.) When either side
  won't compile, fall back to a template-only compare (`instance`/`module`/`css` erased) under
  the `render_browser` model — the Svelte 5 compiler's whitespace rules (`render_normalize`)
  plus the browser rules the compile arm applies: block-boundary whitespace vanishes, and a
  quoted single-expression attribute value (`a="{x}"`) compares equal to its bare spelling
  (`a={x}`). That model still over-flags by construction — it compares expression/structure
  syntax that never reaches the render (parens, comment position, `{#await x then y}` ↔
  `{#await x}{:then y}`) — so its divergences are gated against a hand-verified allow-list,
  `BENIGN_FALLBACK_DIVERGENCES` in `phases/render_equivalence.rs`. A divergence **not** on the
  list FAILS (`ValidationError::RenderEquivalenceFallbackDivergence`); a listed entry that stops
  firing FAILS as stale, forcing a re-pin (checked only on an unfiltered run).
- **R3 (ours-transform, both arms — GATES)**: for every `divergent_variant_*` file `V`,
  `ours(V)` renders like `V`. The baseline is the variant itself, never `input` (see the
  scoping note above): ours rewrites `V` to the ephemeral third form, which N11b–d assert to
  be stable and distinct but nothing else render-checks — the formatter is again the sole
  witness to its own rewrite. A compile-arm mismatch is
  `ValidationError::RenderEquivalenceTransformMismatch`; a fallback-arm divergence rides the
  same benign allow-list with an `::ours` key suffix, so the two claims about one file ratchet
  independently.

  ⚠️ **Unlike the `gap_audit` / `blank_audit` ratchets, a line on that list is NOT a known bug** —
  it is a known false positive of the weak oracle. Shrinking the list means *improving the
  oracle*, never fixing the formatter, and each entry carries its rationale. The entries that
  remain are the ones whose retirement would mean reimplementing what the compile arm already
  does (holing out expression subtrees, await-shorthand structural normalization), so they are
  deliberately not pursued. To triage a new one: compile both sides with the fixture's `bind:`
  targets declared as `$state` (the same transform on each) and compare the server output —
  identical ⇒ an oracle artifact to pin, different ⇒ a real render change to fix.

**Scope caveat.** R gates only `tests/fixtures`, whose variants are hand-authored to be
render-equivalent — so it is a *regression guard*, not a discovery tool. The corpus-scale arm
that asks the same question of **real code** is `npm run render:audit -- <paths>` (same oracle,
comparing a file against its own formatted output); it needs the sidecar, so it runs at
release cadence — a leg of `npm run conformance` over the pinned checkouts — rather than in
`npm run check`. See [audits.md §Render-Equivalence Audit](audits.md#render-equivalence-audit-renderaudit).

**Invalid syntax validations (I)** - Syntax rejection tests:

- **I1**: `input_invalid_*.svelte` must fail to parse with BOTH our parser AND Svelte's parser
- **I2**: `input_invalid_*.ts` must fail to parse with BOTH our parser AND acorn-typescript
- **I3**: `input_invalid_*.css` must fail to parse with BOTH our CSS parser AND Svelte's `parseCss`

Validation failures include detailed error messages and fix instructions.

---

## Common Pitfalls

1. **Stale fixtures** → a fixture is stale only when the oracle moved (a Svelte/prettier pin bump) or you just edited it. Verify against the oracles first (`cargo run -p tsv_debug compare`, `canonical_parse`); only a fixture that disagrees with them is regenerated with `npm run fixtures:update -- <pattern>` — never to make a failing test pass
2. **Mixing numbered/unnumbered names** → Use `Comp1`, `Comp2` not `Comp`, `Comp2` (see ./fixture_naming.md)
3. **`unformatted_*` that prettier preserves** → `prettier_variant_*` or `variant_*` — run `fixtures:audit` to classify
4. **`unformatted_*` that prettier does not normalize, in a `_prettier_divergence` dir** → Use `unformatted_ours_*.svelte` instead (plain `unformatted_*` is allowed there only when the dir has no `output_prettier.*` and prettier also normalizes the variant — S9)
5. **Using divergence patterns for temporary gaps** → Only for permanent, intentional differences (see [fixture_workflow.md Golden Rules](./fixture_workflow.md#golden-rules))
6. **Input file AND subdirectories in same dir** → Move input file to a subdirectory (e.g., `overview/`) or move subdirectories elsewhere
7. **Orphan directory (no input, no subdirs)** → Add an input file or delete the directory
8. **"Prettier-stable" by crash, not by design** → prettier-plugin-svelte silently emits the
   **whole `<script>` verbatim** when the embedded formatter throws on a form its `babel-ts`
   parser rejects (e.g. `@(f()).g`, a babel SyntaxError). The sidecar disarms this with
   `PRETTIER_DEBUG=1`: the plugin rethrows, so `fixture_init` / validation report a hard
   prettier error instead of letting a never-formatted input pass F3 byte-identically. Such a
   construct is prettier-unformattable in a `<script>` with no `lang` — cover it parser-only, in
   `<script lang="ts">`, or as pure `.ts`. (Forms that only crash prettier's `typescript` parser,
   e.g. `x?.#a`, format normally in a `<script>` with no `lang` and fail visibly in
   `<script lang="ts">` and as pure `.ts`.) The corpus pipeline (`corpus:compare:format:run`)
   sets the same env, so fallback forms surface as errors there too; only bare prettier
   invocations outside the repo tooling keep the fallback — see the triage caveat in
   [conformance_prettier.md](./conformance_prettier.md).

---

## Troubleshooting

### Quick Decision Tree

```
Test failing?
│
├─ Parser (expected.json mismatch)
│  ├─ Does canonical_parse disagree with expected.json? (oracle moved) → npm run fixtures:update:parsed
│  └─ Otherwise our parser is wrong: diff expected.json <(cargo run -p tsv_cli parse input.svelte --pretty)
│
├─ Formatter
│  ├─ Not idempotent (F1: ours(input) != input) → never stale; fix our formatter
│  ├─ output_prettier.* / an intermediate or audit signature disagrees with live prettier (F2/F4, N7/N10/N12) after a prettier bump → npm run fixtures:update:formatted; another N rule failing after a bump → reclassify the file (npm run fixtures:audit)
│  ├─ Real diff? → cargo run -p tsv_debug compare input.svelte
│  ├─ Stale prettier_nonconvergent.txt (F5)? → prettier converges now; delete the
│  │  marker and document normally (the error's hint names which check failed)
│  └─ Stale prettier_rejects.txt (F6)? → prettier accepts now (delete marker,
│     document normally) or throws a different message (update the marker substring)
│
└─ Normalization (unformatted_* doesn't normalize)
   └─ Check prettier: cargo run -p tsv_debug format_prettier unformatted_X.svelte --no-line-widths | diff - input.svelte
      ├─ Prettier preserves → Use `npm run fixtures:audit` to classify
      │  ├─ Ours normalizes to input → prettier_variant_*
      │  ├─ Ours keeps stable (not input) → variant_*
      │  └─ Ours rewrites to a third stable form (neither input nor the variant) → divergent_variant_*
      └─ Prettier normalizes → fix our formatter
```

### When Tests Fail - Troubleshooting Procedures

#### 1. Understand the Fixture

Read what the fixture tests:

```bash
cat tests/fixtures/css/at_rules/container_spacing_prettier_divergence/input.svelte
```

Fixture names and content should be self-explanatory. Check for README.md in complex fixtures (escapes, entities, spec edge cases).

#### 2. Compare Outputs

```bash
# Visual diff with prettier (shows formatting differences)
cargo run -p tsv_debug compare tests/fixtures/svelte/elements/block_siblings/input.svelte

# AST comparison (semantic equivalence check)
cargo run -p tsv_debug ast_diff tests/fixtures/svelte/elements/block_siblings/input.svelte
```

#### 3. Inspect ASTs (If Needed)

```bash
# Our parser's AST (JSON)
cargo run -p tsv_cli parse tests/fixtures/typescript/statements/if/basic/input.svelte --pretty

# Expected AST (source of truth)
cat tests/fixtures/typescript/statements/if/basic/expected.json | jq '.'

# Official parsers for comparison
cargo run -p tsv_debug canonical_parse tests/fixtures/svelte/blocks/each/basic/input.svelte --parser svelte
cargo run -p tsv_debug canonical_parse tests/fixtures/typescript/syntax/comments/hashbang/input.ts
```

### Common Failure Modes

Failure → diagnostic — fix:

- Parser (AST mismatch) → `diff <(jq . expected.json) <(cargo run -p tsv_cli parse input.svelte --pretty | jq .)` — May be stale: `npm run fixtures:update:parsed -- <pattern>`. Otherwise fix parser.
- Formatter (not idempotent, F1) → `cargo run -p tsv_debug compare input.svelte` — Never stale: `fixtures:update:formatted` regenerates only prettier's claim files, never the input. Fix the formatter — never adjust fixtures.
- Formatter (a generated prettier claim file disagrees with live prettier: F2/F4, N7/N10/N12) → stale after a prettier pin bump: `npm run fixtures:update:formatted -- <pattern>`, then read the diff. A hand-classified variant (N1/N3/N6/N8/N9/N11) failing after a bump is reclassified with `npm run fixtures:audit -- <pattern>`.
- Validation (structure) → Read the error message — Delete identical files, ensure `expected.json` exists, check naming conventions.
- Panic (`[Panic] validation panicked: panicked at <file>:<line>:<col>: …`) → the report names the panic's location — Fix the panic. It is caught per fixture: that fixture fails, named, and every other fixture is still graded (both `fixtures:validate` and `fixtures_tests` build under unwinding profiles, so the catch is reachable).

Fixtures exist to catch bugs — they're doing their job when they fail. Never adjust fixtures to work around formatter bugs; fix the code instead.

#### Unformatted Variant Doesn't Normalize (Prettier Variant Discovery)

**Symptom**: Validation error: "unformatted_*.svelte variants don't normalize to input.svelte"

Prettier doesn't normalize the variant to the baseline — **usually a prettier quirk.**

**Diagnostic procedure:**

```bash
# Step 1: Check what prettier does with the variant
cargo run -p tsv_debug format_prettier tests/fixtures/css/at_rules/container_spacing_prettier_divergence/unformatted_ours_compact.svelte --no-line-widths 2>/dev/null > /tmp/prettier_variant.svelte

# Step 2: Compare with input.svelte
diff tests/fixtures/css/at_rules/container_spacing_prettier_divergence/input.svelte /tmp/prettier_variant.svelte
```

**If outputs differ:** Prettier preserves some formatting difference. Continue to Step 3.

```bash
# Step 3: Check if prettier is idempotent with the variant
cargo run -p tsv_debug format_prettier /tmp/prettier_variant.svelte --no-line-widths 2>/dev/null > /tmp/prettier_variant2.svelte
diff /tmp/prettier_variant.svelte /tmp/prettier_variant2.svelte
```

**Interpretation:**

- Outputs identical (no diff) — ✅ **Prettier quirk found!** Create `_prettier_divergence/` fixture (see Step 4)
- Outputs differ — ⚠️ Prettier is not idempotent - investigate further (possible prettier bug)

**Step 4: Create prettier_variant fixture**

1. **Create new directory** with `_prettier_divergence` suffix:
   ```bash
   mkdir tests/fixtures/css/at_rules/feature_name_prettier_divergence
   ```

2. **Move files** from base fixture:
   - `input.svelte` → our normalized canonical output (proper spacing)
   - `prettier_variant_X.svelte` → the quirky variant that prettier preserves
   - `README.md` → document the quirk with spec references

3. **Update base fixture**: Add README pointing to the divergence fixture (if relevant)

4. **Generate expectations**: `npm run fixtures:update:parsed -- feature_name_prettier_divergence`

5. **Validate**: `npm run fixtures:validate -- feature_name_prettier_divergence`

**Example:** See `container_spacing_prettier_divergence/` - prettier preserves compact spacing in `@container` and `@media` queries but normalizes it in `@supports`.

### Advanced Debugging

#### Compare Formatter Output Directly

```bash
# Quick comparison with prettier
cargo run -p tsv_debug compare --content '<div><div>text</div><div>text</div></div>' --parser svelte

# Compare specific fixture
cargo run -p tsv_debug compare tests/fixtures/svelte/elements/block_siblings/input.svelte
```

#### AST Round-Trip Verification

```bash
# Single file (parse → format → parse → compare ASTs)
cargo run -p tsv_debug ast_diff input.svelte

# Two files (compare ASTs)
cargo run -p tsv_debug ast_diff input.svelte output_prettier.svelte

# Inline content
cargo run -p tsv_debug ast_diff --content '<div>test</div>' --parser svelte
```

#### Measuring Line Widths

When creating `long` fixtures or debugging line wrapping behavior, use `line_width` to measure line lengths:

```bash
# Measure all lines in a file
cargo run -p tsv_debug line_width tests/fixtures/css/values/functions/gradient_long/input.svelte

# Output shows:
# Line 1: 7 chars (0 tabs = 0, content = 7) ✓
# Line 2: 7 chars (1 tabs = 2, content = 5) ✓
# Line 3: 48 chars (2 tabs = 4, content = 44) ✓
# Line 4: 100 chars (2 tabs = 4, content = 96) ⚠️  EXACTLY print_width (100)
# ...
# Summary: 0/17 lines exceed print_width (100)
```

A line over the limit is marked `✗ EXCEEDS print_width (100)` and counted in the summary.

**Measure specific line:**

```bash
cargo run -p tsv_debug line_width tests/fixtures/css/values/functions/gradient_long/input.svelte --line 4
# Line 4: 100 chars (2 tabs = 4, content = 96) ⚠️  EXACTLY print_width (100)
#   		background: linear-gradient(0deg, #000 0%, #111 20%, ... #55555 100%);
```

**Tab width calculation:**

- Each `\t` counts as `tabWidth` chars (default: 2, matching prettier's `tabWidth: 2`)
- **Indentation tabs DO count** toward line length (matches prettier's behavior)
- Total = (tab_count × tabWidth) + content_length

**Boundary testing for `long` fixtures:** a **100-char** line fits printWidth and must stay inline; a **101-char** line must wrap if the feature supports wrapping (✗). Pin both at the exact boundary.

Use it to verify test data actually exceeds 100 chars, pin `long` fixtures at the exact boundary, debug why lines do/don't wrap, and check tab-width calculations against prettier.

**JSON output for tooling:**

```bash
cargo run -p tsv_debug line_width input.svelte --json
# {"lines": [{"line": 1, "total": 45, "tabs": 1, ...}, ...]}
```

#### Inspect Test Implementation

Key test files:

- `tests/fixtures_tests.rs` - Unified fixture validation (parser + formatter)
- `crates/tsv_debug/src/fixtures/` - Fixture data model (`model.rs`), discovery (`discovery.rs`), and variant discovery (`variants.rs`)
- `crates/tsv_debug/src/fixtures/validation/` - Validation logic: structure rules (`structure.rs`), per-phase checks (`phases/`), typed errors (`errors.rs`), summary printing (`summary.rs`)
- `crates/tsv_debug/src/cli/commands/fixtures_*` - Fixture commands (`fixtures_validate/` is a module directory)

**See [fixture_workflow.md](./fixture_workflow.md#quick-reference) for command reference.**

---

## Variants and Divergence Patterns

### Variant Rules

**The primary purpose of `unformatted_*` variants is to expose formatter bugs and edge cases.** They stress-test normalization by using unusual formatting that should collapse to the canonical input.

For step-by-step creation, see [fixture_workflow.md Step 6](./fixture_workflow.md#step-6-validate--variants). For naming conventions, see [fixture_naming.md](./fixture_naming.md#variant-file-naming).

**Key rules:**

- Regular directories: `unformatted_*.*` — normalizes with BOTH formatters
- `_prettier_divergence` directories: `unformatted_ours_*.*` — normalizes with our formatter only; plain `unformatted_*` only where the dir has no `output_prettier.*` and prettier also normalizes it (S9)
- `_spaces` variants should include: extra spaces around operators/parens (`( x )`, `< T >`), newlines mid-expression, and mixed indentation. Random mid-construct newlines should collapse; intentional multi-line newlines (after `{`) should preserve.

**Interpreting variant results:**

| Prettier Result        | Our Formatter Result   | Action                                    |
| ---------------------- | ---------------------- | ----------------------------------------- |
| Normalizes to baseline | Normalizes to baseline | Valid variant                             |
| Normalizes to baseline | Differs from baseline  | Formatter bug — fix it                    |
| Preserves difference   | Normalizes to baseline | Enhancement (tsv better than prettier)    |
| Preserves difference   | Keeps the same form    | Not a normalization test — re-home as `variant_*` (dual-stable) |
| Preserves difference   | Rewrites to a 3rd form | Not a normalization test — re-home as `divergent_variant_*`             |

### Formatter Divergence: output_prettier.svelte

**Rarely needed** — only for permanent prettier bugs or spec violations.

#### Decision Framework

**The spec is the source of truth; prettier-matching is the default tie-breaker, not the goal.** When the CSS/JS/Svelte spec defines canonical behavior, tsv follows it even when prettier's output is itself valid; prettier-matching applies when the spec is silent or permissive (most of the time). So when `output_prettier.svelte` appears (auto-generated by `fixtures_update_formatted`), adopt it unless prettier conflicts with a spec-defined canonical form, has a documented bug, or moves comments to different syntactic positions (see [conformance_prettier.md Comment Position Philosophy](./conformance_prettier.md#comment-position-philosophy)):

```bash
cp output_prettier.svelte input.svelte && rm output_prettier.svelte
npm run fixtures:update
```

- Spec defines a canonical form prettier doesn't emit — Diverge — follow the spec (document with spec refs)
- Prettier output correct or cosmetic difference — Adopt prettier
- Prettier has documented bug / violates spec — Consider divergence (needs strong justification + README)
- Prettier moves comments to different position — Diverge — preserve user's comment placement
- An unexamined preference, or "not implemented yet" — Adopt prettier. A deliberate, cataloged `◆design_choice` is a divergence ([conformance_prettier.md §Decision Framework](./conformance_prettier.md#decision-framework))

The empty custom-property value divergence ([CSS: Values](./conformance_prettier_css.md#css-values)) is the canonical example of row 1: every spacing variant is valid CSS that prettier preserves verbatim, but the spec trims the whitespace and defines a single-space serialization, so tsv normalizes to that one form.

**Worked example:** `polygon_long/output_prettier.svelte` appears — prettier keeps the `.long` case inline where ours wraps at the threshold. Prettier's behavior is consistent with other function wrapping, so adopt it with the two commands above.

When `output_prettier.*` exists, prettier baseline validation (F3) is skipped — F2 checks the file matches prettier instead.

**`output_prettier.*` is a claim about prettier only.** F2 pins prettier's first pass on the
input and F4/F4b its chain to a fixed point; nothing grades what *tsv* does with that form.
tsv's answer is one of three classes — it **holds** prettier's form, **normalizes** it back to
input, or rewrites it to a **third** stable form — and only two are expressible today, each by a
byte-copy of `output_prettier.*` under a variant name: a `variant_*` copy claims *holds* (N9), a
`divergent_variant_*` copy claims *third form* (N11). *Normalizes* has no marker: a
`prettier_variant_*` copy is refused as redundant (`RedundantPrettierVariantMatchesOutputPrettier`),
so that claim lives in README prose only. A copy also drifts silently — `fixtures:update:formatted`
regenerates `output_prettier.*` but never a copy of it — so prefer stating the class in the README
and reading it live with `npm run fixtures:audit -- -v <pattern>`, whose `output_prettier.*` row
(`ours -> self` / `ours -> input` / a novel form) is the grade. A validator-computed grade of that
row is the intended replacement for the copies.

---

### Svelte Parser Divergence

For **permanent, intentional** parser differences (spec compliance, Svelte bugs), use `expected_ours.json` + `expected_svelte.json`. Both must exist together; `expected.json` cannot coexist with them. Requires `_svelte_divergence` directory suffix and README.md documenting what differs, why, and spec references. Key order alone is never such a difference, nor is the oracle's module dialect: the two files must differ as values (S17), since tsv's key order and its import/export shape are its own ([conformance_svelte.md §Key Order](./conformance_svelte.md#key-order), [§Module dialect](./conformance_svelte.md#module-dialect)).

```
nth_child_of_svelte_prettier_divergence/
├── input.svelte              # li:nth-child(2n of .item) { }
├── expected_ours.json        # Our AST (spec-compliant: selector inside Nth node)
├── expected_svelte.json      # Svelte's AST (flattens selector as sibling)
└── README.md                 # Spec compliance vs Svelte behavior
```

When the canonical parser is expected to fail (tsv over-accepts): `expected_svelte.json` contains `{"error": "failed to parse"}`. P3 grades the marker live, so it holds only while the canonical parser still rejects.

**tsv over-rejection (`tsv_rejects.txt`)**: the *inverse* case — tsv rejects an input the
canonical parser **accepts** (a spec-stricter parse than acorn's). tsv produces no AST, so
`expected_ours.json` can't express it, and it isn't an `input_invalid_*` (which requires *both*
parsers to reject). A `_svelte_divergence` dir carries `input.*` + `tsv_rejects.txt` (the
expected tsv-error substring) + `expected_svelte.json` (the canonical AST) + README — no
`expected.json` / `expected_ours.json`, no format-claim files. The validator live-verifies
that tsv still rejects with the pinned substring and the canonical parser still accepts and
matches `expected_svelte.json` (F7/S20), so a canonical-parser bump that starts rejecting the
input surfaces the dead divergence.

**When no fixed point carries the divergence.** `input.*` must be a prettier fixed point
(F3) and the two ASTs must differ on it (S17). A parse divergence reachable only from a
spelling prettier rewrites — every acorn-rejected form of `a ? (b) : c => d` prints as
`a ? b : (c) => d`, which acorn accepts — has no `input.*` to live in. Pin it as a
**formatting claim** instead: a plain fixture whose `unformatted_<what moved>` variant
holds the divergent spellings (both formatters must normalize them to the fixed point,
and the formatted form discriminates the reading), plus a node-type test under
`tests/` that asserts the tree directly. Check for this before designing the fixture:
run prettier on the spelling, then `canonical_parse` its output. Precedents in
./conformance_svelte_ts.md §TypeScript Corrections: the `export default abstract⏎class`
entry and the return-type-in-a-consequent entry.

Never use for in-progress features or temporary gaps — let the test fail normally. See ./conformance_svelte.md.

---

### Prettier Variant System

> **For the decision framework**, see ./conformance_prettier.md; its §Catalogs table indexes the per-language quirk catalogs.

#### Overview

Document prettier's output when it differs from ours or has multiple stable outputs (quirks).

#### File Patterns

Seven recurring shapes, all in `_prettier_divergence` directories with a README. The
file-kind semantics live in [Pattern Usage Summary](#pattern-usage-summary); the exact
per-kind checks are the S/C/F/N rules in [All Validation Rules](#all-validation-rules).

1. **Prettier outputs something different** — `input.*` + `output_prettier.*` + `unformatted_ours_*.*`.
2. **Prettier has multiple stable outputs (quirks)** — add `prettier_variant_*.*` (stable outputs prettier preserves; may include the normalization target).
3. **Normalization divergence** (`prettier(input) == input`) — `input.*` + `unformatted_ours_*.*` + README only.
4. **Unstable intermediate** (prettier requires two passes) — add `prettier_intermediate_*.*`: `unformatted_ours_X` → prettier → `prettier_intermediate_X` (unstable) → prettier → `input` (stable). Our formatter reaches the stable form in one pass.
   - **4b** — `prettier_intermediate_to_variant_*.*` when prettier's second pass lands on a documented `variant_*`/`prettier_variant_*` instead of `input` (the D → C → B chain; requires the convergence target to exist in the fixture).
   - **4c** — `prettier_intermediate_to_divergent_variant_*.*` when prettier's second pass lands on a documented `divergent_variant_*` (the target N7/N7b can't accept — see N7c; requires a `divergent_variant_*` sibling). Pinned by `typescript/types/union_single_member_head_line_comment_prettier_divergence` (`…_pipe`).
5. **Testing prettier's normalization to its own output** — `unformatted_prettier_*.*` (requires `output_prettier.*`): `prettier(file) == output_prettier.*`; our formatter is not applied to these.
6. **Dual-stable forms** — `variant_*.*`: both formatters keep the file stable; neither normalizes it to `input`.
7. **Divergent-variant forms** — `divergent_variant_*.*`: prettier keeps the form stable; ours rewrites it to a *third* stable form, so three stable forms coexist.

**Notes**:

- In `_prettier_divergence` directories, use `unformatted_ours_*.*` instead of `unformatted_*.*` to indicate that only our formatter normalizes these to input (prettier must NOT normalize to input — N6 verifies the claim; if prettier also normalizes, the validator demands plain `unformatted_*`). See [The `_ours` Naming Convention](#the-_ours-naming-convention).
- `output_prettier.*` and `prettier_variant_*.*` **can have identical content** when prettier's normalization target is also one of its quirky preserved forms.

#### Validation Rules

Each file kind's checks are defined once in [All Validation Rules](#all-validation-rules):
N1/N2 for `prettier_variant_*` (plus C3: differs from input), N5/N6 for
`unformatted_ours_*`, N3/N4 for `unformatted_*`, N7/N7b/N7c for the intermediates (each
requires its same-suffix `unformatted_ours_*` source), N8 for `unformatted_prettier_*`,
N9 for `variant_*`, N11 for `divergent_variant_*`, N12 for
`audit_signature_<suffix>.txt` (which likewise requires its same-suffix source), N10 for
cross-path discovery, and F2 for `output_prettier.*` (which skips F3 — see
[Implicit Skip Behavior](#implicit-skip-behavior)).

**For `audit_signature.txt` (auto-generated; only when `output_prettier.*` exists AND prettier is non-idempotent on it):**

- Pins each step of prettier's chain `prettier(output_prettier)`, `prettier^2(output_prettier)`, ..., up to and including the fixed point
- Generated/updated/removed automatically by `npm run fixtures:update:formatted` — with one refusal: a chain prettier can no longer complete (an error mid-walk) is never auto-deleted; the updater fails and keeps the existing signature for investigation
- F4 byte-checks it against the live chain every run (catching pass-2+ drift F2 misses); F4b polices its ABSENCE, so deleting it fails validation
- The audit (`fixtures:audit`) recognizes fixtures with a matching signature and stops flagging them as novel; signature drift surfaces in audit output as a regenerate prompt
- Format: header comments, then `%%PASS=N%%` (or `%%PASS=N (fixed point)%%`) section headers separating exact pass content. Do not edit by hand — regenerate with `fixtures:update:formatted`
- The whole file must be byte-for-byte what the updater writes for its passes (header, numbering, spacing included), so a change to the emitter fails until the files are regenerated: `tests/audit_signature_canonical_tests.rs` checks every signature in `cargo test` without the sidecar, and F4/N12 report a matching chain in a non-canonical file as `NotCanonical`

**For `audit_signature_<suffix>.txt` (auto-generated; the marker of last resort — see N12 for exactly when it is written):**

- Pins each step of prettier's chain from `unformatted_ours_<suffix>.*`, numbered from pass 1, up to and including the fixed point
- Same file format and the same `fixtures:update:formatted` lifecycle as `audit_signature.txt`; only the anchor and the numbering differ. Several may sit in one directory, one per `unformatted_ours_*` source
- N12 byte-checks it every run and N10 then treats the suffix as documented; its ABSENCE, where an output requires a chain pin, is N10's blocking `UnpinnedPrettierChain`, not a NOTE
- The two cases that reach it (N12): a chain with two or more distinct intermediates (`prettier_intermediate*_*` pins exactly one), and a stable first pass tsv cannot format (so no `prettier_variant_*` / `variant_*` / `divergent_variant_*` is expressible). Everything else keeps a single-form marker

**Example:**

```
scope_complex_prettier_divergence/
├── input.svelte                       # @scope (.card, .panel) { }
├── prettier_variant_spaces.svelte       # @scope ( .card,  .panel ) { } (preserved)
└── unformatted_ours_spaces.svelte     # @scope ( .card ,  .panel ) { } (tsv normalizes)
```

Both test different things:

- `prettier_variant_spaces` proves prettier PRESERVES quirky spacing
- `unformatted_ours_spaces` proves tsv normalizes correctly (no prettier validation)

#### When to Use

⚠️ **RARELY NEEDED** - Use `output_prettier.svelte` only when:

- **Prettier bug** - Prettier violates spec, tsv formats correctly
- **Intentional design choice** - tsv chooses better formatting (very rare)
- **NOT for our in-progress work** - fixtures represent final behavior only

✅ Use `prettier_variant_*.*` when:

- Prettier produces quirky output that it then preserves (has multiple stable outputs)
- File contains **prettier's formatted result** (what prettier outputs), not unformatted input
- Each variant: `prettier(variant) == variant` (idempotent quirk)
- Documenting prettier's quirky behavior
- Can pair with `unformatted_*` where `prettier(unformatted) == prettier_variant` and `tsv(unformatted) == input`

❌ Don't use when:

- Prettier normalizes the variant (use `unformatted_*` instead)
- Testing parser behavior (use `expected_ours.json` pattern)

#### Implicit Skip Behavior

⚠️ When `output_prettier.*` exists, certain validations are **skipped by design**.

**What gets skipped:**

- `output_prettier.*` exists → F2 runs (check file matches prettier), F3 skipped; `unformatted_*` files are banned there (S9 — prettier can't normalize them to input)

**What ALWAYS runs:**

- Our formatter validation (F1 - validates our behavior regardless)
- Prettier baseline (F2, F3, F5, or F6 - exactly one of these always runs; F5 replaces F2/F3 when `prettier_nonconvergent.txt` declares prettier has no fixed point, F6 when `prettier_rejects.txt` declares prettier throws on the input)
- Prettier normalization on `unformatted_*` files (N3) — S9 only allows them where input is prettier-stable, including `prettier_variant_*`-style divergence dirs

> **Exception — `tsv_rejects.txt` (F7).** A tsv-over-rejection fixture short-circuits this entire flow: tsv produces no AST and makes no formatting claim, so the tsv-side (F1 + the parser phases) *and* every prettier baseline are replaced by two checks — tsv must reject with the pinned substring, and the canonical parser must accept and match `expected_svelte.json`. None of the three "always runs" bullets apply to it.

**Key invariant:** Every `_prettier_divergence` directory must document its divergence
with at least one divergence artifact — the exact list is rule **S8-rev** in
[All Validation Rules](#all-validation-rules).

#### Example: CSS Comment Whitespace

**Two fixtures testing prettier's whitespace-preservation quirk around colons:**

```
tests/fixtures/css/tokens/comments/in_property_value_after_colon_prettier_divergence/
├── input.svelte                     # font-size: /* comment */ 12px;  (1 space after :)
├── prettier_variant_spaces.svelte   # font-size:  /* comment */ 12px; (2 spaces)
├── prettier_variant_compact.svelte  # font-size:/* comment */ 12px;   (0 spaces)
├── prettier_variant_newline.svelte  # a third prettier-stable spacing form
└── unformatted_ours_*.svelte        # Normalization variants (tsv-only claims)

tests/fixtures/css/tokens/comments/in_property_value_before_colon_prettier_divergence/
├── input.svelte                     # color /* comment */ : red;  (1 space before :)
├── output_prettier.svelte           # prettier's differing fixed point
├── prettier_variant_spaces.svelte   # color /* comment */  : red; (2 spaces)
├── prettier_variant_compact.svelte  # color /* comment */: red;   (0 spaces)
└── unformatted_ours_*.svelte        # Normalization variants (S9: no plain unformatted_* beside output_prettier)
```


#### Best Practices

- **Descriptive names**: Variant files should clearly explain WHAT differs (e.g., `prettier_variant_spaces.svelte` for "2 spaces")
- **Document WHY**: Use fixture README to explain WHY the quirk exists
- **Don't overuse**: Only add when documenting real prettier behavior
- **Keep input canonical**: `input.svelte` remains the source of truth for standard formatting

---

### Invalid Syntax Pattern: input_invalid_* Files

Test that parsers correctly **reject** invalid syntax.

#### Overview

`input_invalid_*` files document syntax that is intentionally rejected by parsers. They:

1. Document what's disallowed (reference for users)
2. Test that our parser correctly rejects invalid syntax
3. Prevent regressions (accidentally accepting invalid code)

#### File Naming

- `input_invalid_*.svelte` - Invalid Svelte/TypeScript syntax in Svelte context
- `input_invalid_*.ts` - Invalid TypeScript syntax (rare, file-level only)
- `input_invalid_*.css` - Invalid CSS syntax

Files are placed alongside `input.svelte` in existing fixture directories. Multiple invalid files per fixture are allowed: `input_invalid_decl.svelte`, `input_invalid_param.svelte`, etc.

#### Validation Rules

- `.svelte` — Must fail BOTH our parser AND Svelte's parser
- `.ts` — Must fail BOTH our parser AND acorn-typescript
- `.css` — Must fail BOTH our CSS parser AND Svelte's `parseCss`

#### Example

```
contextual_keywords/async_await_as_identifiers/
├── input.svelte                       # Valid async/await usages
├── expected.json
├── input_invalid_await_const.svelte   # const await = 'a'; (invalid)
├── input_invalid_await_param.svelte   # function fn(await: string) {} (invalid)
└── input_invalid_await_let.svelte     # let await = 'a'; (invalid)
```

#### Best Practices

- **One syntax error per file** - Makes errors clear and specific
- **No `{}` blocks** - Don't wrap code in blocks to make it "valid elsewhere"
- **Minimal content** - Just the invalid syntax, nothing extra
- **No expected.json** - These files don't parse, so no AST output

---

### Combining Fixture Patterns

Combine multiple patterns when an edge case needs more than one kind of record (e.g., a CSS comment where prettier's output, its stable variants and tsv-only authorings all need records).

**Example:** `css/tokens/comments/in_property_value_before_colon_prettier_divergence/` combines `output_prettier.*`, `prettier_variant_*` and `unformatted_ours_*` - see [Prettier Variant System](#example-css-comment-whitespace) above.

Every pattern's validations are the rules in
[All Validation Rules](#all-validation-rules); structure validation is always enforced.

---

## Reference

### Fixture Generation Commands

- **`fixtures_update_parsed`** - Updates parser expectations
  - Generates `expected.json` from the input type's canonical parser — Svelte's parser, acorn-typescript at the fixture's goal, or `parseCss` — with every `loc` / `name_loc` stripped (the span-only wire)
  - Generates `expected_ours.json` + `expected_svelte.json` when divergence exists (`expected_svelte.json` takes the error marker only when the canonical parser rejects; a sidecar failure fails the fixture and writes nothing)
  - Regenerates every variant parse pin (`expected_<stem>.json`, P4) a fixture holds
  - Generates `expected_svelte.json` alone for a `tsv_rejects.txt` fixture (canonical parser only — tsv emits no AST; fails loudly if the canonical parser rejects, i.e. the divergence is dead)

- **`fixtures_update_formatted`** - Updates formatter outputs
  - Generates `output_prettier.*` when prettier differs from input
  - Auto-deletes `output_prettier.*` if identical to input
  - Generates/updates/removes the `prettier_intermediate*_*` files and the audit signatures (`audit_signature.txt`, `audit_signature_<suffix>.txt`)

- **`fixtures_update`** - Updates everything: calls both `fixtures_update_parsed` and `fixtures_update_formatted`

- **`fixtures_validate`** - CI validation: fixtures are up to date; structure, file consistency, and idempotency hold

See implementation in `crates/tsv_debug/src/cli/commands/fixtures_*` (`fixtures_validate/` is a module directory)

### Related Documentation

- **./conformance_prettier.md** - Prettier-divergence frame + §Catalogs index (per-language catalogs alongside it)
- **./conformance_svelte.md** - Svelte parser compatibility documentation
- **./fixture_naming.md** - Fixture naming conventions
- **[CLAUDE.md](../CLAUDE.md)** - High-level project and fixture concepts
