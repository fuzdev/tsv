# test262 Conformance Workflow

> Systematic workflow for improving parser conformance against the ECMAScript test suite

## First Step: Load Conformance Doc

**ALWAYS start by reading the conformance documentation:**

```bash
cat docs/conformance_test262.md
```

This document contains:

- Current full-suite results (§Current Results — refresh after conformance work)
- Scope (what's tested vs skipped) and test directory priorities
- The command interface and frontmatter/execution design
- Design decisions (Module strict, Script by directive, Annex B out)

**This workflow doc describes HOW to work. The conformance doc describes WHAT we're testing against.**

---

## Core Rule: ONE FAILURE CATEGORY AT A TIME

**Process failures by pattern. Never try to fix multiple unrelated issues at once.**

### Single-Category Workflow

```bash
# 1. Run test262 with filter to find a failure pattern
cargo run -p tsv_debug test262 language/expressions --verbose 2>&1 | head -100

# 2. Identify a pattern (e.g., "arrow function" or "class" related failures)
# 3. Create minimal reproduction
cargo run -p tsv_cli parse --content 'a /* comment */ => x' --parser typescript --pretty

# 4. Follow the fix workflow below
```

**For each failure pattern, one of three outcomes:**

**A) Out of scope** → Document and move on

- AnnexB web-compat features (a declared non-goal — tsv is not a web browser host)
- Runtime/resolution phase errors (we only test parsing)

**B) Early error detection missing** → Lower priority, track for later

- Duplicate parameter detection
- A decimal-digit `NotEscapeSequence` in an untagged template (`` `\08` ``, `` `\7` ``) — a malformed escape, and a legacy string escape in strict code, already reject
- These parse successfully but should fail

**C) Parser bug** → Create fixture, **★ GET APPROVAL ★**, implement fix

**Tip — let the differential pre-sort A/B/C.** The
[differential vs oxc-parser](./conformance_test262.md#differential-comparison-tsv-vs-oxc-parser)
already buckets every graded test, which short-circuits this triage: a positive
*tsv-rejects-oxc-accepts* failure is almost always **(C) a parser bug** (a real
parser handles it); a positive *both-reject* is **(A) out of scope** (shared
limitation / test artifact); a negative *oxc-rejects-tsv-accepts* is **(B) a
missing early error** (the enumerated target list). Start from those lists rather
than eyeballing raw failures.

---

## Workflow Phases

```
DISCOVER → CATEGORIZE → CHECK FIXTURES → CREATE FIXTURE (if missing) → IMPLEMENT → VERIFY
                                  ↓                   ↓
                            Exists?              ★ USER APPROVAL
                            Skip to IMPLEMENT       REQUIRED
```

---

## Phase 1: Discover

### Run test262 with Filters

```bash
# Full suite (slow)
cargo run -p tsv_debug test262

# Filter by directory (recommended for focused work)
cargo run -p tsv_debug test262 language/expressions
cargo run -p tsv_debug test262 language/statements
cargo run -p tsv_debug test262 language/types

# Only positive tests (should parse but don't)
cargo run -p tsv_debug test262 --positive-only --verbose

# Only negative tests (should fail but parse)
cargo run -p tsv_debug test262 --negative-only --verbose

# List tests without running
cargo run -p tsv_debug test262 language/expressions/arrow --list
```

### Interpret Results

Example output (numbers illustrative — positive conformance is currently 100%, so
this shows the *shape* when positive failures exist; current full-suite results are
in [conformance_test262.md §Current Results](./conformance_test262.md#current-results)):

```
Results:
  Positive tests: 41000 passed, 1100 failed
  Negative tests: 1400 passed, 3000 failed
  Skipped:        900 (Annex B: 790, runtime: 60, resolution: 50)

Pass rate: 42400/46500 (91.2%)
```

**Focus areas:**

- **Positive failed**: Parser rejects valid syntax (higher priority)
- **Negative failed**: Parser accepts invalid syntax (early error detection)

---

## Phase 2: Categorize

### Priority Matrix

- Positive failed, many tests — **High** — Fix immediately - blocking valid code
- Positive failed, few tests — Medium — Fix when addressing related code
- Negative failed, early error — Lower — Track for later - code runs but shouldn't
- Sloppy-mode required (`noStrict`) — **Graded** — a sloppy `Script` run, no prefix
- AnnexB features — Skip — web-compat, a declared non-goal (a `noStrict` test under
  `test/annexB/`); the rest of that subtree is graded

### Common Failure Patterns

**Positive failures (should parse but don't):**

- None today — positive conformance is 100% and pinned; a new failure is a regression `conformance:test262` fails on.

**Negative failures (should fail but parse):**

- Duplicate parameters
- Rest parameter with initializer `[...x = y]`
- Escaped reserved words `\u0061wait`
- Strict-mode early errors other than the three the parser enforces (`with`, leading-zero literals, legacy string escapes)

### Tracking Template

When you find a new pattern, document it:

```markdown
### [Pattern Name]

**Test filter:** `cargo run -p tsv_debug test262 language/path/pattern`
**Tests affected:** ~N tests
**Example test:** test/language/expressions/example.js
**Type:** positive-failed | negative-failed
**Priority:** high | medium | lower
**Related fixture:** tests/fixtures/typescript/... OR "none"
**Status:** discovered | fixture-created | implemented | verified
```

---

## Phase 3: Fixture Review

Before creating fixtures, check if the pattern is already covered.

### Search Existing Fixtures

```bash
# TypeScript expression fixtures
ls tests/fixtures/typescript/expressions/

# Search by keyword
find tests/fixtures -name "*arrow*" -type d
grep -r "pattern" tests/fixtures/typescript/
```

### Load Naming Conventions

**ALWAYS read before creating fixtures:**

```bash
cat docs/fixture_naming.md
```

---

## Phase 4: Fixture Creation

**CRITICAL: Create fixtures BEFORE changing code.**

### 4.1 Create Minimal Reproduction

Extract the failing pattern from test262:

```bash
# Read the test file
cat ../test262/test/language/expressions/arrow-function/example.js

# Test with our parser
cargo run -p tsv_cli parse --content 'a /* comment */ => x' --parser typescript --pretty

# Compare with canonical (acorn)
cargo run -p tsv_debug canonical_parse --content 'a /* comment */ => x' --parser typescript
```

### 4.2 Create Fixture with `fixture_init`

Follow the standard TDD workflow ([fixture_workflow.md](./fixture_workflow.md) — read it
plus [fixture_naming.md](./fixture_naming.md) first). `fixture_init` prettier-formats the
input and generates `expected.json` in one step, so the input is format-stable by
construction — never hand-write `input.*` with `mkdir` + a text editor, which yields
fixtures that fail F1.

**Prefer `.svelte`** (exercises the same parser, has canonical source). Use `.ts` only for
file-level features that can't exist inside `<script>` (e.g., hashbang at byte 0).

```bash
cargo run -p tsv_debug fixture_init tests/fixtures/typescript/[category]/[pattern_name] \
  --content '<script lang="ts">const f = (a) /* comment */ => x;</script>'
```

### 4.3 Validate Structure

```bash
# First, verify fixture structure (skip our parser/formatter)
npm run fixtures:validate -- [pattern] --prettier-only

# Then see our parser fail
npm run fixtures:validate -- [pattern]
```

The fixture **should fail** at this point. This is correct - it defines the target behavior.

### 4.4 ★ GET USER APPROVAL ★

**STOP HERE. Do not proceed without approval.**

Present to user:

- Fixture location and content
- Which test262 tests this addresses
- What parser behavior needs to change

---

## Phase 5: Implement

**User has approved. Now fix the parser.**

### 5.1 Locate Relevant Code

```
crates/tsv_ts/src/parser/    # TypeScript parser
crates/tsv_ts/src/lexer/     # Tokenization
crates/tsv_lang/src/         # Shared utilities
```

### 5.2 Make Changes

Fix the parser to handle the pattern correctly.

### 5.3 Verify Fix

```bash
# Fixture passes
npm run fixtures:validate -- [pattern]

# Test262 tests pass
cargo run -p tsv_debug test262 [filter] --verbose
```

---

## Phase 6: Verify

### Re-run test262

```bash
cargo run -p tsv_debug test262
```

Confirm:

- Pass rate improved
- Specific test category passes
- No regressions

Then refresh [conformance_test262.md §Current Results](./conformance_test262.md#current-results)
with the new counts.

### Run the Gates

```bash
npm run check                  # the standing gate suite (no test262 leg)
npm run conformance:test262    # the test262 release gate: `test262 --gate`
```

The release gate enforces `POSITIVE_PASSED_PIN`, a fixed positive-parse count — a change that moves
it re-pins the count in `test262.rs` and its mirror `TEST262_POSITIVES_PIN` in
`benches/js/lib/gate_counts.ts` together ([gate_counts.md](./gate_counts.md)).

---

## Quick Reference

```bash
# Discover failures
cargo run -p tsv_debug test262 --positive-only --verbose 2>&1 | head -50

# Reproduce specific test
cat ../test262/test/language/path/to/test.js
cargo run -p tsv_cli parse --content '...' --parser typescript

# Compare with canonical parser
cargo run -p tsv_debug canonical_parse --content '...' --parser typescript

# Validate fixture
npm run fixtures:validate -- pattern

# Full validation
npm run check
```

---

## Anti-Patterns

### Never Do These

1. **Fix parser before fixture exists** — fixtures define correct behavior; without one there's
   no specification.
2. **Modify expected.json to make tests pass** — it comes from the canonical parser; if tests
   fail, fix our parser.
3. **Try to fix multiple unrelated failures at once** — each pattern needs focused attention;
   mixing fixes makes debugging harder.
4. **Skip the approval gate** — user approval confirms the fixture is correct, and catching errors
   early saves rework.
5. **Add AnnexB features without discussion** — Annex B is out of scope by design (tsv is not a
   web browser host); adding it is a major scope change (core sloppy mode is already parsed).

### Red Flags

- "Let me just fix this one thing" — Missing fixture first
- Many unrelated changes in one PR — Not focused on single pattern
- Pass rate dropped — Regression introduced
- Modified expected.json — Hiding parser bug
