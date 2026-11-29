# Divergence Detector

> Programmatic detection of known formatting divergences

The divergence detector is integrated into `corpus_compare_format.ts` and automatically identifies known differences documented in the `conformance_prettier*.md` family (the frame plus its per-language catalogs).

## Architecture

```
benches/js/
├── corpus_compare_format.ts          # Uses divergence detection
├── divergence_audit.ts        # Cross-references patterns vs docs (its root: roots/divergence_audit.ts)
├── lib/
│   ├── corpus.ts              # Corpus loading
│   ├── diff.ts                # Diff utilities + DiffHunk extraction
│   ├── canonical.ts           # Prettier wrapper
│   ├── ffi.ts                 # Native FFI
│   │
│   └── divergence/            # Divergence detection module
│       ├── mod.ts             # Main exports
│       ├── safety.ts          # Safety check (differential char-frequency vs prettier)
│       ├── patterns.ts        # Hunk-aware pattern detectors (PATTERNS), with traceability
│       ├── expected_errors.ts # Expected-error fixtures (parse-rejection cases)
│       ├── fixture_cases.ts   # Drives the detectors against committed divergence fixtures
│       ├── fixture_io.ts      # The fixture reads, over a read-only handle on tests/fixtures
│       ├── panic_errors.ts    # Crash classification: a tsv panic or WASM trap vs a rejection
│       └── validation.ts      # Audit: cross-ref patterns vs conformance_prettier*.md
```

## Hunk-Aware Detection

Pattern detection operates at the **diff hunk** level, not the whole file. Each diff between Prettier and our formatter is split into contiguous groups of changes (hunks). Patterns must explain specific hunks, not just match global file properties.

This prevents masking: if a file has two hunks and only one is explained by a known pattern, the file is classified as `partial` instead of being hidden as `known`.

### Classification

- **`all_explained`** → `known_divergence`: Every hunk explained by at least one pattern
- **`partial`** → `partial_divergence`: Some hunks explained, some not (needs investigation)
- **`none_explained`** → `unknown_diff`: No hunks explained by any pattern

When a file also has a **safety violation** (real data loss vs prettier), reclassification
to `known_divergence` requires **`safety_vouched`**, which is stricter than
`all_explained`:

1. every hunk is explained (as above), **and**
2. every **char-risky** hunk — one whose own added/removed lines move the semantic
   character count (`hunk_alters_semantic_chars`, using the same folding/exclusion rules
   as the whole-file check) — is claimed by a pattern that declares
   `may_alter_char_frequency`.

The second condition exists because `all_explained` is a *set-cover over hunk indices*: it
cannot distinguish the hunk that carried the flagged characters from one that merely sits
in the same file. On `prettier/tests/format/html/tags/tags.html` the entire char delta comes
from three `<i … />` → `<i …></i>` expansions in one hunk, yet two unrelated
boundary-whitespace hunks were equally load-bearing for the downgrade — a change to the
pattern claiming *those* would have flipped the file into the gated `safety_violation`
bucket with no formatter change at all. Scoring each hunk on its own lines restores the
causal link: a whitespace-only hunk is never char-risky, so it can neither vouch nor, by
regressing, collapse the verdict.

`may_alter_char_frequency` is opt-in and defaults to `false`, so the gate **fails closed** —
a pattern that has not answered the question cannot excuse content loss, and a new pattern
is safe by omission. Declaring it is a promise that the pattern's own `detect` carries a
content-preservation proof; the current set is `bom_strip` (byte-exact BOM prefix test),
`leading_zwnbsp` (the source holds a U+FEFF ahead of its content, ours past the BOM tsv writes
holds as many U+FEFFs as the source past its own, and past that BOM and the kept U+FEFF, ours is
prettier's output byte for byte), `self_closing_nonvoid` (matching tag
names on both sides), `comment_preserved` (the comment text must appear in ours), `css_scss_directive_number` (identical non-numeric skeleton
*plus* equal numeric-token counts, so a number may be re-spelled but never dropped), and
`css_line_comment_freeze` (the same skeleton-and-count proof). A
pattern that legitimately changes char counts without declaring it surfaces loudly as a
SAFETY failure the first time it fires — which is the intended way to discover one.

See `corpus_compare_format.ts` and the safety section below.

### DiffHunk Type

```typescript
interface DiffHunk {
	index: number; // 0-based hunk index
	lines: DiffLine[]; // All diff lines in this hunk (incl. context)
	ours_range: { start: number; end: number } | null; // Line range in our output (null if only removals)
	prettier_range: { start: number; end: number } | null; // Line range in prettier output (null if only additions)
	added_lines: string[]; // Lines we added (ours-only)
	removed_lines: string[]; // Lines we removed (prettier-only)
}
```

## Commands

```bash
# Compare corpus against Prettier (uses divergence detection)
npm run corpus:compare:format -- ../some-project
npm run corpus:compare:format -- ../some-project --explain        # Show which patterns matched
npm run corpus:compare:format -- --all --audit-patterns              # Per-pattern coverage with samples

npm run divergence:audit          # Human-readable report
npm run divergence:audit -- --json # Machine-readable JSON

npm run test:node                 # pattern tests and the fixture-coverage audit
```

`divergence:audit` runs every pattern against every documented fixture's committed prettier
forms and reports which are actually DETECTED, plus the `fixtures[]` listing drift as separate
bookkeeping; it exits 1 on a genuine detection gap. `test:node` runs the synthetic
positive/negative (overmatch-rejection) unit tests and a read-only behavioral
fixture-coverage audit that drives each detector against its own committed fixtures (input ==
ours, output_prettier == prettier) and fails if a pattern stops claiming a hunk in a fixture
it lists.

## Traceability

Every pattern in `patterns.ts` includes:

- `conformance_sections` - Which sections of the `conformance_prettier*.md` family it covers
- `fixtures` - An **explicit assertion** that this pattern detects these
  `*_prettier_divergence` fixtures. **Enforced**: the behavioral fixture-coverage audit
  (`fixture_coverage_test.ts`, in `npm run check`) drives each pattern against the
  fixtures it lists and fails if one stops being detected, or if a listed path names no
  directory on disk.

**Coverage is computed, not declared.** `npm run divergence:audit` answers "is this
documented divergence detected?" by running `detect_divergences` — the same classifier the
corpus comparison uses — against each fixture's committed prettier forms
(`fixture_cases.ts`, shared with the test above — no build, no sidecar, ~0.2 s for the
whole set). Going through the classifier rather than looping `detect()` is deliberate: it
inherits both the per-pattern language filter and the three-level hunk coverage, so a
fixture with an unexplained hunk left over is reported **partial**, never folded in with
the fully-explained ones. A binary detected/undetected metric would re-introduce, one
level up, precisely the masking that hunk-aware detection exists to prevent.

It does **not** read the answer out of the `fixtures[]` arrays: those are a hand-maintained
mirror of a computable fact, and the two diverge badly — most detected fixtures are simply
unlisted. That drift produces mislistings and stale paths, so listing gaps are reported as
bookkeeping, below the detection headline, and only a genuine gap (a fixture pinning a
prettier form that no pattern explains) exits 1.

A fixture that pins **no** prettier form — no `output_prettier.*`, no
`prettier_variant_*`/`prettier_intermediate_*`/`divergent_variant_*`, and not an
unambiguous N10 case — is reported **ungradeable**: detection can't be asked of it, so it
counts as neither a success nor a gap. The report gives both rates (over all documented,
and over the gradeable subset) rather than folding it into either.

**Coverage is partial by design** — some documented
divergences have no detector, and a few deliberately never will: the `typescript/chain-expression`
optional-chain paren torture files mix a tsv-keeps/prettier-strips correctness divergence *and* its
reverse in one file, so any detector reaching them would have to claim the ours-side strip direction
— masking the paren-strip correctness family — and is left undetected. The "we preserve / Prettier
drops a comment" family (Svelte `expr_trailing`, `debug_comment`) is claimed by the dedicated
`comment_preserved` pattern, which keys on the *added*-comment direction — the direction
`comment_position`'s content guard cannot claim, since a dropped comment is absent from prettier's
output. Genuinely-uncovered divergences surface in the audit's uncovered list rather than being
falsely claimed by a pattern that cannot actually detect them.

## Pending work

The audit's report **is** the work-list — these numbers move as detectors are widened,
so read them live (`npm run divergence:audit`) rather than trusting the counts here.
Four buckets, in rough priority order:

1. **Undetected** — a documented divergence pinning a prettier form that no
   pattern explains at all. The headline gap.

   A triage of this bucket found **none of it uncovered by design**: the two
   deliberate exclusions named above don't reach it (the `chain-expression` files
   are prettier's own suite, so they land in the corpus `unknown` bucket, not here;
   the preserve-a-dropped-comment family is `comment_preserved`'s). Every entry is a
   real gap. What remains clusters as: "prettier drops content tsv keeps" (dropped
   directive modifiers, a dropped `catch error`, a dropped `a:` destructure rename —
   several are prettier *correctness* bugs worth a look on their own terms), which need
   `may_alter_char_frequency` and so carry a much higher bar; CSS escape-opacity cases
   (prettier inserts a space after a `\`), detectable but risky
   because escape opacity is a recurring **tsv** bug class and a detector there could
   mask the next one; and a long tail of one-off CSS value/at-rule forms, width
   cases, and comment-relocation residue.

   One sub-family in that tail is a **doc question, not a detector question**:
   `export default /* c */⏎x` and its siblings are pure one-level re-indents whose
   shape `forced_continuation_indent` already handles, but the comment is a *block*
   comment. §Uniform Forced-Continuation Indent states its rule for `//` specifically
   — a line comment runs to end-of-line, so it *forces* the break — whereas a `/* */`
   forces nothing and the break is the author's. tsv indents both the same way, so
   either the section grows a bullet covering the author-broken case or these stay
   undetected; widening the detector ahead of that decision would put it out of step
   with the rule it cites.
2. **Partial** — a pattern explains the divergence but leaves an adjacent hunk
   unclaimed. Not a mystery, and quieter than it sounds: typically the diff splits one
   logical change across hunk boundaries (a dangling `) {` line), or the detector claims
   *some* instances of a repeated divergence but not all — `css/selectors/combinators/
   column_prettier_divergence` pins four identical `||` combinators and the pattern
   claims three. **These are worth closing, and demonstrably**: the corpus classifies by
   the same rule, so a partial fixture is a real file landing in the pinned `partial`
   bucket instead of `known`. Widening `comment_position` to split prettier's *merged*
   trailing-line-comment form (`a // c1 // c2`) closed fixture partials and moved one
   real corpus file (`js/for-of/comments.js`) partial→known, ratcheting
   the pinned `partial` count down.

   The **indentation** shape is not leftover reflow: for those fixtures the indent
   shift *is* the whole divergence — the sanctioned [§Uniform Forced-Continuation
   Indent](conformance_prettier.md#uniform-forced-continuation-indent) rule, where a
   line comment forces a construct's tail onto a continuation line that tsv indents one
   level and prettier keeps flush. `forced_continuation_indent` covers it across the
   sites that section enumerates (annotation `:`, declaration and module headers,
   prefix type operators, the before-`:` key gap). Its declaration-header clause is
   closed to the three **reserved** keywords (`function`/`class`/`enum`): with the name
   on the next line, a contextual keyword is not a declaration at all — Svelte's parser
   and prettier both reject `interface`/`namespace`/`module` there, and all four tools
   read `type` as an expression statement — so those cannot produce the divergence.
   It stays safe to apply broadly because it is keyed on the construct head *above* the
   hunk carrying the comment that forced the break: an ordinary indentation defect has no
   such comment and is never claimed, so the detector cannot mask the tsv defect class it
   most resembles.

   Of the remainder, the ones **some pattern also LISTS** are ratcheted by
   `KNOWN_PARTIAL` in `fixture_coverage_test.ts` — a listed fixture going partial fails
   the gate, and an entry that stops firing fails too, so the list mirrors the live set
   and can only shrink.
3. **Ungradeable** — the fixture pins no prettier form at all, so detection is
   unanswerable. Not a detector gap: either the fixture gains a witness file, or it stays
   honestly unmeasurable.
4. **Explained but unlisted** — pure bookkeeping. The detector sees them; no
   `fixtures[]` array says so. Listing one buys an explicit per-pattern assertion (the
   gated test) at the cost of a hand-maintained entry that can drift, so this is
   deliberately **not** a backlog to burn down — list a fixture when you want that
   specific assertion pinned, not to make a number go up.

Note that a pattern detecting no *documented* fixture is not thereby dead —
`empty_statement_removal` detects none yet fires on corpus files, so check
`--audit-patterns` (the corpus-side view) before concluding. A pattern dead by every
measure (0 corpus files, 0 committed fixture pairs, 0 documented) is deleted, not kept as
a placeholder.

## Pattern Registry

The patterns live in the `PATTERNS` array in `patterns.ts`, ordered from **most specific
to most broad** so each hunk gets the most precise explanation possible — a narrow
language/feature pattern claims a hunk before the broad `fill_101_boundary` /
`comment_position` fallbacks ever see it. Rough tiers, specific → broad:

1. **Language-specific narrow patterns** — BOM stripping, the kept leading U+FEFF,
   self-closing normalization, empty-statement removal, …
2. **CSS patterns** — at-rule spacing/wrapping, selectors, comments, SCSS directives, …
   (followed by `format_ignore_preserved` — directive-driven suppression, the most
   specific signal there is, placed ahead of every layout heuristic)
3. **Feature patterns** — template-literal width, embedded-language and jest-each
   template bodies, member-expression call, nullable union type argument, the hugged
   sole-parameter object type, the curried-callee callback, `block_expression_logical`, …
4. **Svelte element/block patterns** — `inline_content_hug`, `short_expr_100`,
   `comment_preserved`, …
5. **Semantic preservation patterns** — `instantiation_parens`,
   `single_type_param_comma`, `block_comment_computed_member`, `block_comment_chain`,
   `jsdoc_type_cast_parens`
6. **Broad fallbacks, run last** — `css_value_wrap`, `fill_101_boundary`,
   `comment_position`

`patterns.ts` is the source of truth for the full list and each pattern's
`conformance_sections` / `fixtures`; `npm run divergence:audit` prints, per pattern,
both the `listed` count (its `fixtures[]` entries) and the measured `detects` count, plus
overall detection (a `detects 0` pattern is not thereby dead — see
[Pending work](#pending-work)). Each pattern's `detect()` returns
`hunk_indices` identifying which specific hunks it explains.

## Safety Checks

`check_safety_vs_prettier()` runs before divergence detection to catch **bugs**
(data loss).

Uses **character frequency comparison**: counts semantic characters (letters,
digits, brackets, operators) in source vs formatted output. If source has more
of any character, content was lost.

Excluded from counting (formatters legitimately change these):

- Whitespace: space, tab, newline, carriage return
- Quotes: `' " \`` (style normalization)
- Parens: `( )` (optional in arrow params)
- Separators: `, ;` (trailing commas, ASI)

Safety violations fail the corpus check immediately - they are never skipped.

### Differential against prettier (false-positive guard)

The check is **differential**, not absolute. Comparing OUR output's character
deltas directly against source over-reports: every place we legitimately
normalize the way prettier does (removing a redundant leading `|` in
`type A = | C` → `type A = C`, number normalization, CSS keyword lowercasing)
drops the source character count and would be flagged as data loss even though
we match prettier.

Prettier is the source of truth, so any transformation prettier _also_ performs
is not data loss. `check_safety_vs_prettier(source, ours, prettier)` computes
per-character deltas for **both** outputs against source and reports only the
remainder our output incurs beyond prettier:

```
real_lost[c]  = max(0, ours_lost[c]  − prettier_lost[c])
real_added[c] = max(0, ours_added[c] − prettier_added[c])
```

A violation survives only when our output drops/adds a character that prettier
preserves. This subsumes an `ours !== prettier` guard (when `ours === prettier`,
every delta matches prettier's and the real set is empty) and, unlike that
all-or-nothing guard, isolates a real loss in a file that _also_ contains an
unrelated shared normalization.

The algorithm lives only in `lib/divergence/safety.ts`; it runs in-process on
strings already in the process heap (source, tsv's output, prettier output), so it
never shells out — per-file cost is dominated by the prettier format call.

**Reading a violation:** each char shows its `real` count with shared context —
the first labeled `(ours N, prettier M)`, the rest bare `(N, M)`:

```
content_lost: 7 beyond prettier — '|'×2 (ours 28, prettier 26), '/'×2 (2, 0), '*'×2 (2, 0), '4'×1 (1, 0)
```

The `'|'×2 (ours 28, prettier 26)` reads as: of the 28 pipes our output dropped,
26 are shared with prettier (a normalization, not loss) and only 2 are real. The
`(2, 0)` entries are fully real — prettier dropped none.

### The ours-side width guard (print-width laundering)

Every "prettier overran the width, we broke it" pattern needs an ours-side half, and it
is a **width** test, not a line count. A hunk where tsv breaks *more* lines than prettier
and still leaves one at 105 satisfies "we re-wrapped" while grading nobody's column, so a
count-only guard files a real over-width line as the sanctioned print-width divergence.
That laundering has no other instrument: `width:audit` is the only gate that measures a
column and it runs over `tests/fixtures` alone, so real-code over-width is visible only
here. `ours_holds_print_width` (strict) and `ours_spent_every_break` (below) are that
half, and `long_line_rewrapped` bundles it for the long-line patterns.

**The forced overrun.** "Ours holds 100 everywhere" is too strong on its own, because
[§Print Width Philosophy](./conformance_prettier.md#print-width-philosophy) sanctions a
line tsv *cannot* break — *a line tsv can break is a line tsv does break*, so an
unbreakable atom stands, and `width_audit_known.txt` pins each such shape. The middle
term is `overrun_is_forced(line, regime)`: an over-width ours line is excused only when
its content offers tsv **no seam at all**.

There is no one seam test, so the regime is chosen per hunk (`overrun_regime`) by
language AND region:

| regime | seam | atom it admits |
| --- | --- | --- |
| `css` | a space or comma at paren/bracket depth 0, after the `prop:` head is stripped | one component value — `url(data:…)` at 123 columns, the IE `filter: progid:…(…)` at 112 |
| `svelte_text` | any whitespace, `{`/`}` or `<`/`>` left after the comment interiors are removed | a bare word, alone or welded to a comment across a boundary that carries no whitespace |
| `none` | — | nothing; the strict reading, and what every unrecognized position gets |

The regime is why the test cannot be written once: whitespace is the fill's seam in
Svelte text and means nothing two lines away in a `<script>`, where a member chain breaks
with no whitespace in it at all. Each test is written to fail closed — an unmatched
`<!--`, a torn-open tag, a `{tag}` that breaks internally all read as seams and simply go
unclaimed — because a wrong answer here is a laundered over-width bug.

**`svelte_text` inverts the code-region scanner's safe direction, and has to say so.**
`raw_code_regions` is non-greedy, so a `</script>` written inside a *string* closes the
region early. That errs toward a smaller region, which under-claims for a consumer asking
"is this in a `<style>`?" — and *over*-claims for one asking "is this in the template?",
where the stranded script tail is handed the Svelte-text licence. Reachable, not
hypothetical: a whitespace-free member chain at 111 columns after such a string reads as
one bare word and was claimed. `code_regions_are_reliable` closes it — every
`<script`/`<style` marker must land inside a computed region, and a file where one does
not falls back to `'none'` wholesale.

**Residuals, stated rather than papered over.** This is a silhouette argument on finished
text, the same kind [audits.md §Print width](./audits.md#print-width-audit-widthaudit)
calls unclosable in general — *nothing in the finished text distinguishes a seam tsv
declined from one it never had*. What makes it usable here is that it whitelists shapes
that are atomic under any layout (one CSS component value; a bare word) instead of trying
to read the seam, and that every unsure case answers "seam". Two known narrowings live
with it: a hunk straddling a `</style>` boundary takes the CSS regime for all its lines
(`is_in_css_context` keys on the hunk's first line, shared with other detectors), and a comment tsv split across lines reads as a seam on each of them.

**Every long-line pattern routes through the helper.** `short_expr_100` hand-rolled the
count arm alone (`{#if}` in prettier's 101–110 band, `added_lines.length >
removed_lines.length`) and carried the same hole; it takes the shared shape via
`max_width`. `member_expression_call` still makes no prettier-width claim at all — it
guards on the count plus a content check blind only to whitespace outside strings (both
layouts of one call hold the same tokens) — so the width half needs its own rationale rather than being folded in
silently.

## Overmatching Audit

A pattern that matches a hunk it shouldn't will mark a real bug (or real data loss) as
`known`. Two layers guard against this:

- **Behavioral + unit tests** (`npm run test:node`): synthetic positive cases,
  overmatch-**rejection** negative cases (a bug-shaped diff must return `null`), and the
  fixture-coverage audit. New patterns must add a negative for the false-positive scenario.
- **Corpus spot-check**: per-pattern report of what each pattern claims, with sample diffs.

```bash
npm run corpus:compare:format -- --all --audit-patterns  # what each pattern claims, with samples
npm run test:node                            # unit and behavioral tests
```

**Audit workflow:**

1. Run `npm run corpus:compare:format -- --all --audit-patterns` to see what each pattern claims
2. For each pattern, review the sample diffs shown
3. If a claimed diff doesn't match the documented divergence:
   - The pattern's detection logic is too broad — tighten it (prefer reusing the shared
     `long_line_rewrapped` helper, which bundles the ours-side re-wrap guard)
   - Add a negative test case in `patterns_test.ts` for the false-positive scenario
4. Run `npm run test:node` to verify no regressions

## Adding New Patterns

1. Document the divergence in the language's `docs/conformance_prettier_*.md` catalog
2. Create fixture in `tests/fixtures/.../..._prettier_divergence/`
3. Add pattern to `benches/js/lib/divergence/patterns.ts`:

```typescript
const new_pattern: DivergencePattern = {
	id: 'pattern_id',
	description: 'What this pattern detects',
	languages: ['svelte', 'typescript'], // or ['css']
	conformance_sections: ['Section Name'], // From the conformance_prettier*.md family
	fixtures: ['path/to/fixture_prettier_divergence'], // Relative to tests/fixtures/
	detect(ctx) {
		// Use find_matching_hunks to identify which hunks this pattern explains.
		// For long-line "prettier kept it wide, we re-wrapped" divergences, prefer
		// the shared long_line_rewrapped helper — it bundles the ours-side guard.
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			// Check hunk.added_lines, hunk.removed_lines, or range-based lookups.
			return; /* condition */
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'pattern_id',
				confidence: 'likely', // 'certain' | 'likely' | 'possible'
				hunk_indices,
				reason: 'Human-readable explanation',
			};
		}
		return null;
	},
};
```

4. Add positive + negative (overmatch-rejection) tests to
   `benches/js/lib/divergence/patterns_test.ts`. Only list a fixture in `fixtures` if the
   pattern genuinely detects it — the behavioral fixture-coverage audit fails otherwise, so
   don't list a divergence the pattern structurally can't claim (reassign it to the pattern
   that does, or leave it honestly uncovered).
5. Add to `PATTERNS` array (respect tier ordering: specific before broad)
6. Run `npm run test:node` to verify tests pass
7. Run `npm run divergence:audit` to verify coverage
