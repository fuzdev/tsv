/**
 * Divergence pattern detection - identify known intentional differences from Prettier.
 *
 * Each pattern corresponds to a documented divergence in the `conformance_prettier*.md` family.
 * These are NOT bugs - they are design choices.
 *
 * Patterns are ordered from most specific to most broad, but that ordering is
 * PRESENTATIONAL, not semantic: `detect_divergences` runs every pattern and
 * records every match — it does not stop at the first, and no pattern suppresses
 * another. Multiple patterns CAN claim the same hunk, and each computed field
 * (`explained_hunks`, `unexplained_hunks`, `classification`, `safety_vouched`)
 * is set-based, so a reordering yields byte-identical results. What the order
 * buys is that the most specific pattern is named FIRST where matches are joined
 * for display, which is the useful thing when triaging a file with several.
 */

import type { DiffHunk, DiffLine } from '../diff.ts';
import type { Language } from '../types.ts';
import { hunk_alters_semantic_chars } from './safety.ts';

export interface DetectionContext {
	/** Original source code */
	source: string;
	/** Our formatter output */
	ours: string;
	/** Prettier's output */
	prettier: string;
	/** Line-based diff between prettier and ours */
	diff: DiffLine[];
	/** Diff hunks extracted from diff (contiguous change groups) */
	hunks: DiffHunk[];
	/** Source language */
	language: Language;
	/** Pre-computed by enrich_detection_context — patterns use these instead of splitting */
	ours_lines?: string[];
	prettier_lines?: string[];
	/** Pre-computed <script>/<style> regions for Svelte files (char + line spans) */
	ours_code_regions?: CodeRegion[];
	prettier_code_regions?: CodeRegion[];
	/**
	 * Whether `ours_code_regions` sliced cleanly — see [`code_regions_are_reliable`].
	 * Read only by the consumer whose safe direction is a BIGGER region.
	 */
	ours_code_regions_reliable?: boolean;
}

export interface DivergenceMatch {
	/** Pattern ID (matches the `conformance_prettier*.md` family) */
	pattern: string;
	/** Detection confidence */
	confidence: 'certain' | 'likely' | 'possible';
	/** Indices of hunks this pattern explains */
	hunk_indices: number[];
	/** Human-readable explanation */
	reason: string;
}

export interface DivergencePattern {
	/** Pattern ID (matches fixture naming convention) */
	id: string;
	/** Human-readable description */
	description: string;
	/** Languages this pattern applies to */
	languages: Language[];
	/** Section names from the `conformance_prettier*.md` family this pattern covers */
	conformance_sections: string[];
	/** Fixture paths (relative to tests/fixtures/) this pattern should detect */
	fixtures: string[];
	/**
	 * Whether this pattern's transformation can legitimately change semantic character
	 * counts — adding or removing letters, digits, or brackets, as opposed to only
	 * reflowing whitespace/quotes/commas/parens (the chars SAFETY already excludes).
	 *
	 * Only a pattern declaring this may vouch for a hunk that carries a SAFETY
	 * differential (see `detect_divergences`'s `safety_vouched`). Optional and defaulting
	 * to `false` so the gate fails CLOSED: a pattern that has not thought about the
	 * question cannot excuse content loss, and a new pattern is safe by omission.
	 *
	 * Setting this `true` is a promise that the pattern's own `detect` carries a
	 * content-preservation proof for whatever it claims — as `bom_strip` (byte-exact BOM
	 * prefix test), `self_closing_nonvoid` (matching tag names on both sides) and
	 * `comment_preserved` (the comment text must appear in ours) each do.
	 */
	may_alter_char_frequency?: boolean;
	/** Detection function */
	detect: (ctx: DetectionContext) => DivergenceMatch | null;
}

/** tsv's print width — the column every ours-side width test is asked against. */
const PRINT_WIDTH = 100;

/**
 * Calculate visual width of a line (tabs = 2 spaces).
 *
 * Exported so the tests measure width the same way the detectors do — a second
 * copy there would let the two drift, and every width-keyed pattern is judged
 * against it.
 */
export function visual_width(line: string): number {
	let width = 0;
	for (const char of line) {
		width += char === '\t' ? 2 : 1;
	}
	return width;
}

/** Escape `text` for use verbatim inside a `RegExp` source — every metacharacter backslashed. */
const escape_regex = (text: string): string => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

export interface HunkCoverageResult {
	/** All hunks in the diff */
	hunks: DiffHunk[];
	/** Pattern matches with hunk associations */
	matches: DivergenceMatch[];
	/** Set of hunk indices explained by at least one pattern */
	explained_hunks: Set<number>;
	/** Hunk indices not explained by any pattern */
	unexplained_hunks: number[];
	/** Overall classification */
	classification: 'all_explained' | 'partial' | 'none_explained';
	/**
	 * Whether this coverage may excuse a file-level SAFETY differential.
	 *
	 * Stricter than `classification === 'all_explained'`, and deliberately a separate
	 * question: every hunk that actually moves the semantic character count must be
	 * claimed by a pattern declaring `may_alter_char_frequency`. Whitespace-only hunks
	 * still need explaining for the ordinary `partial`/`unknown` bucketing, but they can
	 * no longer prop up a SAFETY downgrade they had no part in causing.
	 */
	safety_vouched: boolean;
	/** Indices of hunks whose own added/removed lines move the semantic char count */
	char_risky_hunks: number[];
}

/**
 * Find hunk indices where the predicate matches.
 */
function find_matching_hunks(hunks: DiffHunk[], predicate: (h: DiffHunk) => boolean): number[] {
	const indices: number[] = [];
	for (const hunk of hunks) {
		if (predicate(hunk)) {
			indices.push(hunk.index);
		}
	}
	return indices;
}

/**
 * Get prettier lines within a hunk's prettier range.
 */
function prettier_lines_in_hunk(prettier_lines: string[], hunk: DiffHunk): string[] {
	if (!hunk.prettier_range) return [];
	return prettier_lines.slice(hunk.prettier_range.start, hunk.prettier_range.end + 1);
}

/**
 * Get ours lines within a hunk's ours range.
 */
function ours_lines_in_hunk(ours_lines: string[], hunk: DiffHunk): string[] {
	if (!hunk.ours_range) return [];
	return ours_lines.slice(hunk.ours_range.start, hunk.ours_range.end + 1);
}

/**
 * Did OURS spend every break this hunk offered it — holding the print-width limit
 * wherever it could, and overrunning only where [`overrun_is_forced`] says no break
 * existed?
 *
 * The ours-side half of every "prettier overran the width, we broke" claim, and the
 * one that carries it: a wide PRETTIER line says only that the divergence is
 * width-shaped, so without this the pattern grades nobody's width and files a real
 * tsv over-width line as the sanctioned divergence. That laundering has no other
 * instrument — `width:audit` is the only gate that measures a column and it runs over
 * `tests/fixtures` alone, so real-code over-width is visible only here.
 *
 * A line COUNT is not a substitute: a hunk where tsv breaks more lines than prettier
 * and still leaves one at 105 satisfies "we re-wrapped" and fails this.
 *
 * Empty `added_lines` is the vacuity trap — `every` is true of nothing, so a
 * removal-only hunk (a wide prettier line we simply DELETED) would otherwise read as
 * a print-width rewrap. Zero lines cannot hold a limit, so it is asked explicitly.
 *
 * `regime` says where the hunk is standing, because the seam test cannot be written
 * once — see [`OverrunRegime`]. Everything below this function exists to answer it.
 */
function ours_spent_every_break(hunk: HunkLines, regime: OverrunRegime): boolean {
	return (
		hunk.added_lines.length > 0 &&
		hunk.added_lines.every((l) => visual_width(l) <= PRINT_WIDTH || overrun_is_forced(l, regime))
	);
}

/**
 * The strict reading of [`ours_spent_every_break`]: ours ended up UNDER the limit on
 * every line it emitted, no forced-overrun licence granted. For a caller whose claim is
 * that width, rather than that ours left no break unspent.
 */
function ours_holds_print_width(hunk: HunkLines): boolean {
	return ours_spent_every_break(hunk, 'none');
}

/**
 * The layout regime an over-width ours line's break opportunities are judged against.
 *
 * Break opportunities are language- AND region-specific, so there is no one test:
 * whitespace is the fill's seam in Svelte text and means nothing two lines away in a
 * `<script>`, where a member chain breaks with no whitespace at all. `'none'` is the
 * regime for every position with no sound seam test — it grants no licence, which is
 * why it is also what the strict [`ours_holds_print_width`] asks for.
 */
type OverrunRegime = 'css' | 'svelte_text' | 'none';

/** Which regime governs the ours lines of `hunk`. See [`OverrunRegime`]. */
function overrun_regime(hunk: DiffHunk, ctx: DetectionContext): OverrunRegime {
	if (is_in_css_context(hunk, ctx)) return 'css';
	// `svelte_text` is the one regime whose safe direction is a BIGGER code region, so it is
	// the one that has to ask whether the slicing held ([`code_regions_are_reliable`]).
	if (
		ctx.language === 'svelte' &&
		ctx.ours_code_regions_reliable === true &&
		!overlaps_code_region(hunk.ours_range, ctx.ours_code_regions ?? [])
	) {
		return 'svelte_text';
	}
	return 'none';
}

/** A `<!-- … -->` comment, whose interior no formatter re-wraps. */
const html_comment = /<!--[\s\S]*?-->/g;

/** A declaration's `prop:` head, which is not itself a seam. See [`css_line_has_seam`]. */
const css_declaration_head = /^-{0,2}[A-Za-z_][A-Za-z0-9_-]*:[ \t]+/;

/**
 * Does this CSS line still carry a break opportunity tsv declined to take?
 *
 * The seams a CSS value has are a top-level space and a top-level comma (the
 * space- and comma-separated list wraps); everything nested inside `(…)`, `[…]` or a
 * string is a component value's interior, which neither formatter breaks. So the scan
 * is depth- and quote-aware and asks only about depth 0.
 *
 * The `prop:` head is stripped first, and that is the load-bearing half: the space
 * after the colon is a seam only for a value with two or more top-level parts (the
 * value group has to break for the head to hang), so counting it would call every
 * single-value declaration breakable. What is left after the strip is the value, and
 * a value with no depth-0 separator is one component — an unbreakable atom, whatever
 * its width. Only one head is stripped, so `filter: progid:…` loses `filter:` and
 * keeps the `progid:` that is part of the value.
 */
function css_line_has_seam(line: string): boolean {
	const body = line.trim().replace(css_declaration_head, '');
	let depth = 0;
	let quote = '';
	for (let i = 0; i < body.length; i++) {
		const c = body[i];
		if (quote !== '') {
			if (c === '\\') i++;
			else if (c === quote) quote = '';
			continue;
		}
		if (c === "'" || c === '"') quote = c;
		else if (c === '(' || c === '[') depth++;
		else if (c === ')' || c === ']') depth = Math.max(0, depth - 1);
		else if (depth === 0 && (c === ' ' || c === '\t' || c === ',')) return true;
	}
	return false;
}

/**
 * Does this Svelte TEMPLATE line still carry a break opportunity tsv declined to take?
 *
 * Deliberately the narrowest sound reading rather than "has no whitespace": a fill's
 * seams ARE whitespace, but they are not its only ones — a `{…}` tag breaks internally,
 * a tag's attribute list breaks, and two glued BLOCK elements separate with no
 * whitespace between them. So the atom this grants is the only one with no seam of any
 * kind: after the comment interiors are removed (the one span no formatter re-wraps),
 * what is left must be bare text — no whitespace, no `{`/`}`, no `<`/`>`. That is a
 * single word, possibly welded to comments across a boundary that carries no
 * whitespace and so cannot be broken
 * (`svelte/elements/fill_after_comment_glued_midline_long_prettier_divergence`).
 *
 * An empty remainder is the comment-only line, forced for the same reason.
 *
 * A comment tsv emitted across several lines leaves an unmatched `<!--` here, which
 * reads as a seam and simply goes unclaimed — this errs toward under-claiming
 * everywhere it is unsure, which is the safe direction for a licence.
 */
function svelte_text_has_seam(line: string): boolean {
	const body = line.trim().replace(html_comment, '');
	return /[\s<>{}]/.test(body);
}

/**
 * Is this over-width ours line one tsv could not have made narrower?
 *
 * The third thing between "ours holds the limit" (which files a forced overrun as
 * unexplained) and "ours re-wrapped something" (which grades nobody's width): a line
 * whose content offers tsv no break at all. §Print Width Philosophy sanctions exactly
 * this class — *a line tsv **can** break is a line tsv **does** break*, so a line it
 * cannot break stands — and `width_audit_known.txt` pins ~34 such shapes off the
 * corpus. Without it the `url(data:…)` at 123 columns and the IE `filter: progid:…`
 * at 112 read as unexplained divergences, which is false.
 *
 * Every regime's test names a seam tsv WOULD have taken, so an unrecognized position
 * (`'none'`) grants nothing. A wrong answer here is a laundered over-width bug, so
 * each test is written to fail closed.
 */
function overrun_is_forced(line: string, regime: OverrunRegime): boolean {
	switch (regime) {
		case 'css':
			return !css_line_has_seam(line);
		case 'svelte_text':
			return !svelte_text_has_seam(line);
		default:
			return false;
	}
}

/**
 * The recurring long-line divergence shape: a print-width-driven re-wrap.
 *
 * A hunk matches when prettier has a line satisfying `line_predicate` past print width,
 * AND ours genuinely re-wrapped it: more added lines than removed, every one of them
 * spending the breaks it had ([`ours_spent_every_break`]). `max_width` caps the prettier
 * side for a claim that owns only a band; the LOWER bound is not a knob, it is the
 * constant this whole family is named after.
 *
 * The ours-side evidence is the load-bearing guard: matching solely on a wide prettier
 * line (with no proof OURS broke it into the benign divergent form) is exactly the
 * over-match class that lets a real bug — or worse, a data-loss reclassified as
 * `known_divergence` — slip through. Centralizing the shape here makes the missing-guard
 * mistake structurally hard to reintroduce.
 *
 * The line count is HALF that guard and grades nobody's width: a hunk where tsv breaks
 * MORE lines than prettier and still leaves one at 105 satisfies "we re-wrapped" and is
 * exactly the shape that filed a real over-width bug as this sanctioned divergence. The
 * width half is what answers it, and the count half stays because "ours ended up
 * narrower without adding a line" is a different divergence than this one.
 */
function long_line_rewrapped(
	hunk: DiffHunk,
	ctx: DetectionContext,
	options: { max_width?: number; line_predicate: (line: string) => boolean }
): boolean {
	const max_width = options.max_width ?? Infinity;
	const p_lines = prettier_lines_in_hunk(ctx.prettier_lines!, hunk);
	const has_long_match = p_lines.some((l) => {
		if (!options.line_predicate(l)) return false;
		const w = visual_width(l);
		return w > PRINT_WIDTH && w <= max_width;
	});
	if (!has_long_match) return false;
	if (hunk.added_lines.length <= hunk.removed_lines.length) return false;
	return ours_spent_every_break(hunk, overrun_regime(hunk, ctx));
}

/**
 * A `<script>` or `<style>` region — the two places in a Svelte file whose
 * bytes are program/string content rather than template markup.
 *
 * Carries both coordinate systems because its two consumers need different
 * ones: the boundary-whitespace collapse splices the raw text by CHAR offset,
 * while the hunk-level checks compare LINE ranges. Both are computed in the
 * same pass (see `compute_code_regions`) and cached per side, so neither
 * consumer rescans.
 *
 * The non-greedy body means a `</script>` inside a string ends the region
 * early, erring toward a SMALLER region — which under-claims rather than
 * over-claims for every consumer.
 */
interface CodeRegion {
	kind: 'script' | 'style';
	/** Char offsets into the side's full text, `[start, end)`. */
	start: number;
	end: number;
	/** 0-based INCLUSIVE line range the region spans. */
	line_start: number;
	line_end: number;
}

const raw_code_regions = /<(script|style)\b[^>]*>[\s\S]*?<\/\1\s*>/gi;

/**
 * The `<script>`/`<style>` regions of `text`, in source order.
 *
 * One linear pass: `matchAll` yields non-overlapping matches in increasing
 * index order, so the newline counter only ever moves forward and the char →
 * line conversion costs one scan of the text total, not one per region.
 */
function compute_code_regions(text: string): CodeRegion[] {
	const regions: CodeRegion[] = [];
	let scanned = 0;
	let line = 0;
	const line_at = (offset: number): number => {
		for (let i = scanned; i < offset; i++) {
			if (text.charCodeAt(i) === 10) line++;
		}
		scanned = offset;
		return line;
	};
	for (const m of text.matchAll(raw_code_regions)) {
		const start = m.index;
		const end = start + m[0].length;
		regions.push({
			kind: m[1].toLowerCase() as CodeRegion['kind'],
			start,
			end,
			line_start: line_at(start),
			line_end: line_at(end)
		});
	}
	return regions;
}

/** Whether a line index falls inside any `<style>` region. */
function is_line_in_style_block(line: number, regions: CodeRegion[]): boolean {
	return regions.some((r) => r.kind === 'style' && line >= r.line_start && line <= r.line_end);
}

/** Whether a hunk's line range overlaps any code region (either kind). */
function overlaps_code_region(
	range: { start: number; end: number } | null,
	regions: CodeRegion[]
): boolean {
	return (
		range !== null && regions.some((r) => range.start <= r.line_end && r.line_start <= range.end)
	);
}

/** A `<script`/`<style` open or close marker — the tags [`raw_code_regions`] pairs up. */
const raw_code_region_markers = /<\/?(?:script|style)\b/gi;

/**
 * Did every `<script`/`<style` marker in `text` land INSIDE one of `regions`?
 *
 * [`raw_code_regions`] is non-greedy, so a `</script>` written inside a STRING closes the
 * region early and strands the real script tail outside it. That errs toward a smaller
 * region, which under-claims for a consumer asking "is this in a `<style>`?" — and
 * OVER-claims for one asking "is this in the template?", where a truncated region hands a
 * run of JS the Svelte-text atom licence ([`overrun_regime`]). Proven reachable: a
 * whitespace-free member chain at 111 columns after such a string reads as one bare word.
 *
 * Rather than teach the region scanner to lex JS strings, the consumer whose safe
 * direction is a BIGGER region asks this and falls back to `'none'` when it answers false.
 * In a clean slice each marker opens or closes its own region and so lies within it; a
 * marker outside one means the pairing did not line up, whatever the cause (a stray
 * closer, an unclosed opener), and the whole file's slicing is untrustworthy.
 */
function code_regions_are_reliable(text: string, regions: CodeRegion[]): boolean {
	for (const m of text.matchAll(raw_code_region_markers)) {
		if (!regions.some((r) => m.index >= r.start && m.index < r.end)) return false;
	}
	return true;
}

/**
 * Pre-compute cached fields on a DetectionContext.
 * Called by detect_divergences before running patterns.
 */
export function enrich_detection_context(ctx: DetectionContext): void {
	ctx.ours_lines = ctx.ours.split('\n');
	ctx.prettier_lines = ctx.prettier.split('\n');
	if (ctx.language === 'svelte') {
		ctx.ours_code_regions = compute_code_regions(ctx.ours);
		ctx.prettier_code_regions = compute_code_regions(ctx.prettier);
		ctx.ours_code_regions_reliable = code_regions_are_reliable(ctx.ours, ctx.ours_code_regions);
	} else {
		ctx.ours_code_regions = [];
		ctx.prettier_code_regions = [];
		ctx.ours_code_regions_reliable = true;
	}
}

/**
 * Check if a hunk's context is within a CSS context.
 * For Svelte files, uses the pre-computed `<style>` regions.
 * For removal-only hunks, checks prettier's regions (not ours).
 */
function is_in_css_context(hunk: DiffHunk, ctx: DetectionContext): boolean {
	if (ctx.language === 'css') return true;
	if (ctx.language !== 'svelte') return false;

	// Use ours range when available; for removal-only hunks, use prettier range
	// against prettier's regions (fixes line index mismatch)
	if (hunk.ours_range) {
		return is_line_in_style_block(hunk.ours_range.start, ctx.ours_code_regions ?? []);
	}
	if (hunk.prettier_range) {
		return is_line_in_style_block(hunk.prettier_range.start, ctx.prettier_code_regions ?? []);
	}
	return false;
}

/**
 * The two line lists a whitespace-shape test reads. Named so the tests can run over a
 * NORMALIZED pair (see [`fold_dropped_closer`]) rather than only over a literal hunk.
 */
type HunkLines = Pick<DiffHunk, 'added_lines' | 'removed_lines'>;

/**
 * A hunk re-rooted past a leading line that is the construct's own HEAD, or `null` when it
 * does not open with one.
 *
 * A continuation hunk normally starts at the continuation, with the head sitting above it in
 * our file. It starts one line EARLIER when the head line itself changed — which it does at
 * an unprefixed `{…}`, where tsv puts a space between the delimiter and a trailing comment
 * (`{ // c`) that prettier welds (`{// c`). That is still a whitespace-only difference, so
 * the head is handed back for the depth measurement and the rest is measured as before.
 *
 * Whitespace-only is checked across the WHOLE line, not just its indent: the difference here
 * is interior.
 */
function split_leading_head(hunk: HunkLines): { head: string; rest: HunkLines } | null {
	const { added_lines: add, removed_lines: rem } = hunk;
	if (add.length < 2 || rem.length < 2) return null;
	const bare = (line: string): string => line.replace(/\s+/g, '');
	if (bare(add[0]) !== bare(rem[0])) return null;
	return {
		head: add[0],
		rest: { added_lines: add.slice(1), removed_lines: rem.slice(1) }
	};
}

/**
 * The same hunk with a construct's CLOSER folded back onto the line above it, or `null`
 * when the hunk is not that shape.
 *
 * tsv drops a braced head's closer to its own line whenever something indents the head's
 * content, so a comment-forced continuation there shows up as ONE more added line than
 * removed (`\texpr}` → `\texpr` + `}`) and the pure-re-indent tests reject it — even though
 * the divergence is still whitespace-only, and still the one §Uniform Forced-Continuation
 * Indent describes ("the `}` column moves with the indent and is the same question").
 * Folding restores the shape those tests were written for.
 *
 * The fold is deliberately narrow: exactly one extra line, made of closers alone. That keeps
 * the safety argument the caller rests on — the folded pair still differs only in
 * whitespace, so claiming the hunk cannot mask a content change.
 */
function fold_dropped_closer(hunk: DiffHunk): HunkLines | null {
	const add = hunk.added_lines;
	if (add.length !== hunk.removed_lines.length + 1 || add.length < 2) return null;
	const closer = add[add.length - 1].trim();
	if (!/^[)\]}]+$/.test(closer)) return null;
	const folded = add.slice(0, -1);
	folded[folded.length - 1] += closer;
	return { added_lines: folded, removed_lines: hunk.removed_lines };
}

/**
 * Whether a hunk is a pure re-indent: ours and prettier carry the same lines in the
 * same order, each differing only by leading whitespace (so no token can be lost),
 * with at least one line's indentation actually changing. Indentation-only by
 * construction, so claiming such a hunk can never mask a content change.
 */
function is_pure_reindent(hunk: HunkLines): boolean {
	const rem = hunk.removed_lines;
	const add = hunk.added_lines;
	if (rem.length === 0 || rem.length !== add.length) return false;
	let any_change = false;
	for (let i = 0; i < rem.length; i++) {
		if (rem[i].replace(/^[ \t]*/, '') !== add[i].replace(/^[ \t]*/, '')) return false;
		if (rem[i] !== add[i]) any_change = true;
	}
	return any_change;
}

/** A line's leading whitespace, the unit indent comparisons are made in. */
function leading_ws(line: string): string {
	return /^[ \t]*/.exec(line)![0];
}

/**
 * Whether our side places a pure-re-indent hunk exactly ONE indent level below
 * the construct head above it — one tab, the only indent tsv emits.
 *
 * Measured against the HEAD, not against prettier's leading whitespace, because
 * that is how §Uniform Forced-Continuation Indent states the rule: the
 * continuation is indented one level so it "reads as part of its construct". What
 * prettier chose to emit is the divergence, so it cannot also be the baseline —
 * keying on it made the gate reject a continuation tsv had placed correctly
 * merely because prettier's own line was oddly indented (`\t {};`, a tab plus a
 * stray space).
 *
 * @param hunk - The pure-re-indent hunk under test
 * @param head - Our line immediately above it (the construct the comment split)
 */
function indents_one_level_below(hunk: HunkLines, head: string): boolean {
	const added = hunk.added_lines;
	const removed = hunk.removed_lines;
	if (added.length === 0) return false;

	// The continuation's FIRST line lands exactly one level below the head.
	const base = leading_ws(head) + '\t';
	if (leading_ws(added[0]) !== base) return false;

	// Every following line is re-rooted onto that base keeping its OWN relative
	// depth. A continuation can be multi-line with internal structure — an
	// intersection hangs its members a further level in — and tsv shifts the whole
	// block, so requiring every line at `base` would reject the very case the
	// pattern exists for.
	const removed_base = leading_ws(removed[0]);
	for (let i = 1; i < added.length; i++) {
		const removed_ws = leading_ws(removed[i]);
		if (!removed_ws.startsWith(removed_base)) return false;
		if (leading_ws(added[i]) !== base + removed_ws.slice(removed_base.length)) return false;
	}
	return true;
}

/**
 * Whether a pure-re-indent hunk is CSS *selector* content — at least one line is a
 * list item (`…,`), a post-pseudo continuation (`):not(…)`), or a pseudo-class
 * function (`:is(`/`:where(`/`:not(`/`:has(`). This is the §CSS: Selectors indent
 * divergence (`compound_args_indent` / `nested_where_is`): tsv keys the extra indent
 * on a real combinator while prettier keys it on a flat `nodes.length > 2` count, so
 * a nested pseudo's argument list sits one level shallower under tsv.
 */
function is_pure_selector_reindent(hunk: DiffHunk): boolean {
	if (!is_pure_reindent(hunk)) return false;
	return hunk.removed_lines.some((l) => {
		const t = l.replace(/^[ \t]*/, '');
		return /,$/.test(t) || /^\)[:.\w]/.test(t) || /:(?:is|where|not|has|matches|any)\(/.test(t);
	});
}

/**
 * Extract comment text content from a line (strip delimiters and whitespace).
 * Returns only the comment token's text, stripping any code that precedes the
 * comment delimiter. Returns `''` when the line has no comment delimiter — the
 * whole code line must never be treated as comment content (that would let
 * comment-position matching key off arbitrary code text).
 */
function extract_comment_content(line: string): string {
	// Line comment: take everything after the FIRST `//`, dropping the code
	// before it (e.g. `foo(); // bar` → `bar`).
	const line_comment_at = line.indexOf('//');
	if (line_comment_at !== -1) {
		return line.slice(line_comment_at + 2).trim();
	}
	// Block comment: take the text after the FIRST `/*`, then strip a trailing
	// `*/` and anything after it (e.g. `foo(); /* a */ bar()` → `a`). When the
	// `*/` is absent (opening-only fragment) keep the remainder of the line.
	const block_open_at = line.indexOf('/*');
	if (block_open_at !== -1) {
		let inner = line.slice(block_open_at + 2);
		const close_at = inner.indexOf('*/');
		if (close_at !== -1) inner = inner.slice(0, close_at);
		return inner.trim();
	}
	// Closing-only fragment: text before the `*/` is the comment continuation.
	const block_close_at = line.indexOf('*/');
	if (block_close_at !== -1) {
		return line.slice(0, block_close_at).trim();
	}
	// No comment delimiter on this line — not comment content.
	return '';
}

/**
 * Every line-comment text on a line, undoing prettier's MERGE of several
 * trailing line comments onto one.
 *
 * `extract_comment_content` takes everything after the first `//`, which is
 * right for one comment but wrong for the merged form: relocating two trailing
 * line comments onto a single line (`a // c1 // c2`) makes the second `//` mere
 * TEXT of the first — the information-losing merge tsv deliberately diverges
 * from by preserving position and continuation-indenting instead
 * (`docs/conformance_prettier.md` §Comment Position Philosophy). Read as one
 * comment, that side's text (`c1 // c2`) matches neither of ours, so the
 * detector missed precisely the canonical instances of the family.
 *
 * Splitting on the inner `//` inverts the merge. A `//` preceded by `:` is
 * skipped so a URL inside a comment (`// see http://x`) stays one text rather
 * than splitting into two spurious ones.
 *
 * Returns `[]` for a line with no `//` (a block comment — the caller falls back
 * to `extract_comment_content`).
 */
export function extract_line_comment_contents(line: string): string[] {
	const start = line.indexOf('//');
	if (start === -1) return [];
	const body = line.slice(start + 2);

	const parts: string[] = [];
	let current = '';
	for (let i = 0; i < body.length; i++) {
		if (body[i] === '/' && body[i + 1] === '/' && body[i - 1] !== ':') {
			parts.push(current);
			current = '';
			i++; // skip the second `/`
			continue;
		}
		current += body[i];
	}
	parts.push(current);

	return parts.map((p) => p.trim()).filter((p) => p.length > 0);
}

/**
 * Check if a comment with the given text content exists in the output.
 * Searches for the text preceded by comment delimiters rather than matching
 * the bare text anywhere — prevents "map" from matching `arr.map(...)`.
 */
function comment_exists_in_output(output: string, text: string): boolean {
	return (
		output.includes(`// ${text}`) || output.includes(`/* ${text}`) || output.includes(` * ${text}`)
	);
}

/**
 * Check if `text` appears as a WHOLE comment line in `output` — i.e. some line
 * whose only comment content (after delimiter stripping) is exactly `text`.
 * Stricter than `comment_exists_in_output`: the prefix-substring form there can
 * match `// ${text}` embedded in a string literal, a longer comment, or a JSDoc
 * ` * ` continuation that merely starts with `text`. Requiring the extracted
 * comment content to equal `text` rejects those — the relocated comment must
 * land as its own comment, not as a fragment of unrelated code or comment text.
 */
function comment_line_exists_in_output(output: string, text: string): boolean {
	return output.split('\n').some((line) => extract_comment_content(line) === text);
}

/**
 * Whole-comment-line contents of the lines immediately bordering a hunk's change
 * range (the line just before its start and just after its end) on one side.
 * Returns the extracted comment content for each border line that is a whole
 * comment line, dropping non-comment / empty borders.
 *
 * Used by `comment_position` Case 3: some sanctioned comment-relocation
 * divergences move a comment that the diff aligns as a CONTEXT (same) line —
 * because the comment text is byte-identical in both outputs — while the
 * surrounding structure (the discriminant parens of an empty `switch`, the
 * `} else {` split, a member chain's break) reshapes into the change hunk. The
 * comment then never appears inside the hunk's own added/removed lines; it sits
 * on the hunk's immediate border. Looking only at the IMMEDIATE border (not a
 * wide window) keeps the comment tied to THIS structural change.
 */
function border_comment_contents(
	lines: string[],
	range: { start: number; end: number } | null
): string[] {
	if (!range) return [];
	const out: string[] = [];
	for (const idx of [range.start - 1, range.end + 1]) {
		const line = lines[idx];
		if (line === undefined) continue;
		const text = extract_comment_content(line);
		if (text.length > 0) out.push(text);
	}
	return out;
}

/**
 * The immediate previous/next lines around the first whole-comment-line in
 * `lines` whose content equals `text`, or `null` when no such comment line
 * exists. Beginning/end of file are reported as sentinels so they compare
 * unequal to any real line.
 *
 * Used by `comment_position` Case 3 to prove a bordering comment actually
 * RELOCATED rather than merely sitting beside a re-wrap: a genuinely relocated
 * comment lands in a different syntactic container, so BOTH its neighbors differ
 * between the two outputs. A stable comment that just happens to precede (or
 * follow) a width re-wrap keeps one neighbor identical — which this lets the
 * detector reject.
 */
function comment_line_neighbors(
	lines: string[],
	text: string
): { prev: string; next: string } | null {
	for (let i = 0; i < lines.length; i++) {
		if (extract_comment_content(lines[i]) === text) {
			return { prev: (lines[i - 1] ?? '~bof').trim(), next: (lines[i + 1] ?? '~eof').trim() };
		}
	}
	return null;
}

/**
 * Whether two trimmed lines begin the SAME element — one is a (non-trivial)
 * prefix of the other. Rejects a FALSE relocation signal: when a stable comment
 * borders a width re-wrap, the element it precedes stays the same but its tail
 * wraps onto extra lines, so the comment's neighbor in one output is a prefix of
 * the neighbor in the other (`e: '${ssss` is a prefix of `e: '${ssss.aaa()}',`).
 * A genuine relocation lands the comment among entirely different tokens, where
 * neither neighbor begins the same element as its counterpart.
 */
function lines_begin_same_element(a: string, b: string): boolean {
	if (a === b) return true;
	const [short, long] = a.length <= b.length ? [a, b] : [b, a];
	return short.length >= 3 && long.startsWith(short);
}

/**
 * Strip ALL whitespace from a string. Used as a content-preservation gate: when
 * `strip_all_ws(ours) === strip_all_ws(prettier)` the entire ours/prettier
 * difference is whitespace-only, so the divergence is provably a pure-layout
 * reflow with no content loss — a single non-whitespace difference anywhere
 * fails the gate and disables the detector (so it can never mask a real loss).
 */
function strip_all_ws(s: string): string {
	return s.replace(/\s+/g, '');
}

/**
 * Line indices in `lines` carrying a tsv-native `format-ignore` directive.
 *
 * Deliberately NOT the `prettier-ignore` family. Both spellings suppress
 * formatting in tsv, but prettier honors only its own — so a `prettier-ignore`d
 * construct is preserved by BOTH tools and produces no divergence at all. Only
 * the tsv-native spelling explains one, which is what keeps this keyed on the
 * actual cause rather than on "an ignore-ish comment is nearby".
 */
function format_ignore_directive_lines(lines: string[]): number[] {
	// The trimmed-content match mirrors `tsv_lang::is_format_ignore_directive` and
	// its two range siblings — the Rust side is the source of truth for the set.
	const directive = /(?:\/\/|\/\*|<!--)\s*format-ignore(?:-start|-end)?\s*(?:\*\/|-->)?\s*$/;
	const found: number[] = [];
	for (let i = 0; i < lines.length; i++) if (directive.test(lines[i])) found.push(i);
	return found;
}

const format_ignore_preserved: DivergencePattern = {
	id: 'format_ignore_preserved',
	description:
		'tsv honors a `format-ignore` directive and emits the construct verbatim; prettier does not recognize it and reformats',
	languages: ['typescript', 'css', 'svelte'],
	conformance_sections: ['Format-ignore directive'],
	fixtures: [
		'typescript/syntax/comments/format_ignore_prettier_divergence',
		'css/syntax/comments/format_ignore_prettier_divergence',
		'svelte/syntax/format_ignore/basic_prettier_divergence',
		'svelte/syntax/format_ignore/js_css_prettier_divergence',
		'svelte/syntax/format_ignore/css_nested_prettier_divergence',
		'svelte/syntax/format_ignore/css_atrule_decl_prettier_divergence',
		'svelte/syntax/format_ignore/range_prettier_divergence'
	],
	detect(ctx) {
		const ours_lines = ctx.ours_lines!;

		// SAFETY GATE — the entire ours/prettier difference is whitespace-only, so no
		// content can be lost: suppressing formatting provably only preserves the
		// author's layout. A single non-whitespace difference anywhere (a dropped
		// comment, a normalized quote, a real content change) fails the gate and
		// disables the detector, so it can never mask a content loss. This is also
		// what makes claiming a whole region sound rather than merely plausible — the
		// same proof `inline_content_block_style` rests on.
		if (strip_all_ws(ctx.ours) !== strip_all_ws(ctx.prettier)) return null;

		// FAMILY SIGNATURE — an actual tsv-native directive, in our output.
		const directives = format_ignore_directive_lines(ours_lines);
		if (directives.length === 0) return null;

		// Claim only hunks at or below the first directive. A divergence ABOVE every
		// directive cannot have been caused by one, and leaving it unclaimed keeps the
		// file `partial` — which is the honest verdict — instead of quietly absorbing
		// an unrelated layout difference into `known`.
		const first = directives[0];
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const start = hunk.ours_range?.start;
			return start != null && start >= first;
		});

		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'format_ignore_preserved',
			confidence: 'certain',
			hunk_indices,
			reason:
				'construct preserved verbatim under a `format-ignore` directive prettier does not honor'
		};
	}
};

/**
 * Strip whitespace AND statement terminators. The content proof for a divergence whose
 * whole subject is WHERE the `;` lands — see [`prettier_ignore_frozen_terminator`].
 *
 * Dropping `;` is sound here and nowhere else: a terminator is already a `FORMATTING_CHAR`
 * the safety check excludes (`safety.ts`), because a statement's terminator is the
 * printer's rather than the author's — both formatters re-emit one, they just disagree
 * about the line it lands on. Everything that is content — every letter, digit, bracket
 * and comment byte — still has to match, in order, or the gate fails and the detector is
 * disabled. A pattern resting on this must NOT declare `may_alter_char_frequency`, so it
 * can never vouch for a SAFETY hunk.
 */
function strip_ws_and_terminators(s: string): string {
	return strip_all_ws(s).replace(/;/g, '');
}

/**
 * Whether a line is ENTIRELY one comment — a `//` line, or a `/* … *\/` that opens and
 * closes on it. A comment merely TRAILING code is not one: the subject of
 * [`clause_terminator_comment_then_blank`] is the own-line comment a clause's terminator
 * gap hoists, and the same file's `for (;;) continue; // comment` spellings are matches on
 * both formatters.
 */
function is_own_line_comment(line: string): boolean {
	const trimmed = line.trim();
	return trimmed.startsWith('//') || (trimmed.startsWith('/*') && trimmed.endsWith('*/'));
}

/**
 * A statement line ending in its OWN `;` — the seam whose terminator gap
 * [`clause_terminator_comment_then_blank`]'s comment was written in.
 *
 * Deliberately not keyed on a clause head. The rule is the seam's, not the clause's: a
 * plain statement's terminator gap hoists its comment exactly as a clause body's does, and
 * the fixture pins both. Keying on `if` / `for` / `while` matched where the divergence was
 * first written down rather than what causes it, and left the plain-seam cells unexplained.
 *
 * A line that is itself a comment, or that closes a block, is not one — `;\s*$` alone would
 * take a `};` or a `/* … *\/;`.
 */
const TERMINATED_STATEMENT = /;\s*$/;

/**
 * The clause tail's hoisted terminator-gap comment, before an author blank.
 *
 * `for (;;) continue⏎// c⏎;⏎⏎fn();` — the comment sits in the clause body's terminator gap.
 * Both formatters hoist it past the `;`; tsv stops at the author's blank and keeps the
 * comment with the statement it was written under, prettier carries it past the blank too
 * and re-attaches it as the NEXT statement's leading comment. Both landings are stable on
 * both formatters, so the only thing that ever differs is which side of the comment the
 * blank line sits on.
 */
const clause_terminator_comment_then_blank: DivergencePattern = {
	id: 'clause_terminator_comment_then_blank',
	description:
		"tsv keeps a clause tail's hoisted terminator-gap comment above the author blank that follows it; prettier carries the comment past the blank, re-attaching it to the next statement",
	languages: ['typescript', 'svelte'],
	conformance_sections: ['Comment relocation'],
	fixtures: ['typescript/statements/for/clause_terminator_comment_then_blank_prettier_divergence'],
	detect(ctx) {
		const ours_lines = ctx.ours_lines!;
		const prettier_lines = ctx.prettier_lines!;

		// CONTENT PROOF — drop the blank lines and the two outputs are the SAME lines, in the
		// same order, indentation included. So the whole divergence is where the blanks sit:
		// no comment crossed a statement, nothing was lost, added, re-indented or re-wrapped.
		// A single non-blank difference anywhere fails this and disables the detector, so it
		// can never absorb a real relocation — which is the neighbouring bug this pattern
		// would otherwise be able to launder.
		const ours_body = ours_lines.filter((line) => line.trim() !== '');
		const prettier_body = prettier_lines.filter((line) => line.trim() !== '');
		if (ours_body.length !== prettier_body.length) return null;
		if (ours_body.some((line, i) => line !== prettier_body[i])) return null;

		// FAMILY SIGNATURE — the sites, read off both outputs so the pattern is keyed on the
		// actual cause rather than on "a blank moved somewhere". In ours a comment sits
		// directly under a clause-bodied statement with the author blank BELOW it; in prettier
		// the same comment line has the blank ABOVE it and code below. The window each site
		// contributes spans the statement, the comment and the blank on both sides, since the
		// line diff resolves the swap by moving whichever of the three it finds cheaper.
		const ours_window = new Set<number>();
		const site_comments = new Set<string>();
		for (let i = 1; i + 1 < ours_lines.length; i++) {
			if (!is_own_line_comment(ours_lines[i])) continue;
			const above = ours_lines[i - 1];
			if (!TERMINATED_STATEMENT.test(above)) continue;
			if (is_own_line_comment(above) || above.trim().startsWith('}')) continue;
			if (ours_lines[i + 1].trim() !== '') continue;
			for (let k = i - 1; k <= i + 2; k++) ours_window.add(k);
			site_comments.add(ours_lines[i]);
		}
		if (ours_window.size === 0) return null;

		// EVERY prettier-side counterpart, not the first: a file exercising the shape spells
		// the same comment text over and over (`// comment` six times in
		// `js/for/continue-and-break-comment-without-blocks.js`), and matching by text alone
		// would pin every site's window onto the first occurrence — leaving the last site's
		// hunk unclaimed and the file `partial`.
		const prettier_window = new Set<number>();
		for (let j = 1; j + 1 < prettier_lines.length; j++) {
			if (!site_comments.has(prettier_lines[j])) continue;
			if (prettier_lines[j - 1].trim() !== '') continue;
			if (prettier_lines[j + 1].trim() === '') continue;
			for (let k = j - 2; k <= j + 1; k++) prettier_window.add(k);
		}
		if (prettier_window.size === 0) return null;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const ours = hunk.ours_range;
			const prettier = hunk.prettier_range;
			if (ours) {
				for (let k = ours.start; k <= ours.end; k++) if (ours_window.has(k)) return true;
			}
			if (prettier) {
				for (let k = prettier.start; k <= prettier.end; k++) {
					if (prettier_window.has(k)) return true;
				}
			}
			return false;
		});

		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'clause_terminator_comment_then_blank',
			confidence: 'certain',
			hunk_indices,
			reason:
				"clause tail's hoisted terminator-gap comment kept above the author blank; prettier carries it past the blank onto the next statement"
		};
	}
};

/**
 * A `prettier-ignore`d statement's frozen slice reaching PAST a comment in its terminator gap.
 *
 * The one place both formatters honor the same directive and still diverge, which is why
 * [`format_ignore_preserved`] deliberately does not look at this spelling. They disagree
 * about the frozen slice's EXTENT, not about the freeze: prettier finds the content end in
 * a comment-STRIPPED copy of the text, so a comment between the content and the `;` falls
 * outside the slice and is re-printed past the re-emitted terminator (`fn(  a  ) /* c *\/;`
 * → `fn(  a  ); /* c *\/`). tsv counts a comment as content and keeps it inside the slice
 * where the author put it — and a `//` additionally owns the rest of its line, so a
 * terminator written below one stays there rather than being pulled up onto a line that
 * would SWALLOW it.
 */
const prettier_ignore_frozen_terminator: DivergencePattern = {
	id: 'prettier_ignore_frozen_terminator',
	description:
		"tsv's `prettier-ignore` slice counts a terminator-gap comment as content and freezes through it; prettier's content end skips comments, so it re-emits the `;` ahead of them",
	languages: ['typescript', 'svelte'],
	conformance_sections: ['Format-ignore directive'],
	fixtures: [
		'typescript/syntax/asi/prettier_ignore_semicolon_detached_comment_prettier_divergence'
	],
	detect(ctx) {
		const ours_lines = ctx.ours_lines!;
		const prettier_lines = ctx.prettier_lines!;

		// CONTENT PROOF — with whitespace and terminators removed the two outputs are
		// character-identical, in order. So nothing was lost, added or reordered: the `;` and
		// the line breaks are the only things that moved, which is exactly what this
		// divergence claims. See [`strip_ws_and_terminators`] for why dropping `;` is sound
		// only for this question.
		//
		// ⚠️ Its blind spot is the one [`format_ignore_preserved`] carries too: a whitespace-only
		// bug INSIDE a frozen slice — tsv reformatting bytes it promised to copy — passes this
		// gate. The freeze's own extent is graded by `ignore:audit`, not here.
		if (strip_ws_and_terminators(ctx.ours) !== strip_ws_and_terminators(ctx.prettier)) {
			return null;
		}

		// FAMILY SIGNATURE — an actual `prettier-ignore` directive in our output. Unlike the
		// tsv-native spelling, this one is honored by BOTH formatters, so the directive alone
		// explains nothing; what does is the frozen slice below it reaching past a comment.
		const directives: number[] = [];
		for (let i = 0; i < ours_lines.length; i++) {
			if (/(?:\/\/|\/\*|<!--)\s*prettier-ignore\s*(?:\*\/|-->)?\s*$/.test(ours_lines[i])) {
				directives.push(i);
			}
		}
		if (directives.length === 0) return null;
		const first = directives[0];

		// …and the TELL that this file's divergence is the terminator's, not some other
		// whitespace the two formatters lay out differently under a freeze. The directive plus
		// the content proof above is NOT enough on its own — every `prettier-ignore` divergence
		// whose slice differs only in layout passes both, and claiming those laundered three
		// unrelated files (a frozen binary's break in `js/ignore/issue-11077.js`, mapped-type
		// members in `typescript/prettier-ignore/mapped-types.ts`, call-argument breaking in
		// `js/ignore/issue-10661.js`) straight into `known`.
		//
		// The tell is a terminator OURS printed on the far side of a comment: a lone `;` line,
		// or one glued to a closing `*​/`. tsv re-glues every terminator it emits itself, so
		// neither survives except inside a frozen slice — and the same line must be absent from
		// prettier's output, which is the statement that prettier put its `;` somewhere else.
		const tell = /^\s*;\s*$|\*\/\s*;\s*$/;
		const has_tell = ours_lines.some(
			(line, i) => i >= first && tell.test(line) && !prettier_lines.includes(line)
		);
		if (!has_tell) return null;

		// Claim only hunks at or below the first directive — a divergence ABOVE every one of
		// them cannot have been caused by a freeze, and leaving it unclaimed keeps the file
		// `partial`, which is the honest verdict, rather than quietly absorbing it into
		// `known`. The same rule [`format_ignore_preserved`] states.
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const start = hunk.ours_range?.start;
			return start != null && start >= first;
		});

		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'prettier_ignore_frozen_terminator',
			confidence: 'certain',
			hunk_indices,
			reason:
				'`prettier-ignore` slice frozen through its terminator-gap comment; prettier re-emits the `;` ahead of the comment'
		};
	}
};

/**
 * A `prettier-ignore` directive TRAILING a `:` head — an object property's key, an annotation —
 * which tsv's placement floor reads as inert and prettier honors.
 *
 * tsv freezes a value only under a directive alone on its line, so `k: // prettier-ignore`
 * leaves the value to format; prettier keeps the comment on the `:` line and freezes the value
 * anyway (though not at a declarator `=` in the same placement, where it reflows too). The two
 * outputs then differ only in the value's whitespace: prettier's is the author's, tsv's is
 * formatted.
 *
 * ⚠️ Its blind spot is [`format_ignore_preserved`]'s: a whitespace-only bug in a value that
 * happens to sit under such a directive passes the content proof. The window is kept to the
 * value's own lines (those indented past the head) so nothing else in the file is absorbed.
 */
const prettier_ignore_trailing_colon_head: DivergencePattern = {
	id: 'prettier_ignore_trailing_colon_head',
	description:
		"a `prettier-ignore` trailing a `:` head (object property, annotation) is inert under tsv's placement floor, so the value formats; prettier freezes it",
	languages: ['typescript', 'svelte'],
	conformance_sections: ['Format-ignore directive'],
	fixtures: [
		'typescript/expressions/objects/value_prettier_ignore_trailing_head_prettier_divergence'
	],
	detect(ctx) {
		const ours_lines = ctx.ours_lines!;

		// CONTENT PROOF — the whole ours/prettier difference is whitespace, so a freeze prettier
		// applied and tsv did not is all that can have happened: nothing was lost, added or
		// reordered. A single non-whitespace difference anywhere disables the detector.
		if (strip_all_ws(ctx.ours) !== strip_all_ws(ctx.prettier)) return null;

		// FAMILY SIGNATURE — a directive TRAILING a `:` on its line in our output (content before
		// the `:` on the same line; an own-line directive, which both formatters honor, never
		// matches), and the window of the value it would have frozen: the lines after it indented
		// past the head's own line. A `case` / `default` label's `:` is excluded — it heads a
		// statement list rather than a value, and nothing pins what prettier freezes there.
		const head =
			/^(\s*)(?!case\b|default\b)\S.*:\s*(?:\/\/\s*prettier-ignore|\/\*\s*prettier-ignore\s*\*\/)\s*$/;
		const value_lines = new Set<number>();
		for (let i = 0; i < ours_lines.length; i++) {
			const m = head.exec(ours_lines[i]);
			if (!m) continue;
			const head_indent = m[1].length;
			for (let k = i + 1; k < ours_lines.length; k++) {
				const line = ours_lines[k];
				if (line.trim() === '' || leading_ws(line).length <= head_indent) break;
				value_lines.add(k);
			}
		}
		if (value_lines.size === 0) return null;

		// A hunk is claimed only when every ours-side line of it lies inside a window — a hunk
		// reaching past the value is something else's.
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const ours = hunk.ours_range;
			if (!ours) return false;
			for (let k = ours.start; k <= ours.end; k++) if (!value_lines.has(k)) return false;
			return true;
		});

		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'prettier_ignore_trailing_colon_head',
			confidence: 'certain',
			hunk_indices,
			reason:
				'`prettier-ignore` trailing a `:` head is inert under tsv, so the value formats; prettier freezes it'
		};
	}
};

// ─── Pattern Detectors ──────────────────────────────────────────────────────
//
// Ordered from most specific/narrow to most broad.
// Specific patterns run first so hunks get the most precise explanation.

// ─── Language-specific narrow patterns ──────────────────────────────────────

const bom_strip: DivergencePattern = {
	id: 'bom_strip',
	description: 'BOM (byte order mark) removed',
	languages: ['svelte', 'typescript', 'css'],
	conformance_sections: ['Whitespace: BOM Handling'],
	// U+FEFF is not in FORMATTING_CHARS, so stripping it moves the semantic count. The
	// detect below is byte-exact (source starts with the BOM, ours does not, prettier does).
	may_alter_char_frequency: true,
	fixtures: [
		'svelte/syntax/whitespace/bom_prettier_divergence',
		'css/tokens/whitespace/bom_prettier_divergence',
		'typescript/syntax/whitespace/bom_prettier_divergence'
	],
	detect(ctx) {
		// Use the `\uFEFF` escape rather than a literal BOM glyph in source — a raw
		// BOM byte in this file is an editing hazard (invisible, easily mangled).
		const BOM = '\uFEFF';
		// Source starts with BOM, our output doesn't
		if (ctx.source.startsWith(BOM) && !ctx.ours.startsWith(BOM)) {
			// Verify prettier keeps BOM
			if (ctx.prettier.startsWith(BOM)) {
				// Find the hunk covering the BOM rather than assuming it is hunk 0:
				// the hunk whose prettier (removed) range starts at source line 0, or
				// failing that whose removed line still carries the BOM.
				const bom_hunk = ctx.hunks.find(
					(h) => h.prettier_range?.start === 0 || h.removed_lines.some((l) => l.startsWith(BOM))
				);
				const hunk_indices = bom_hunk ? [bom_hunk.index] : [];
				return {
					pattern: 'bom_strip',
					confidence: 'certain',
					hunk_indices,
					reason: 'BOM (byte order mark) removed'
				};
			}
		}
		return null;
	}
};

/** The whitespace a source may hold ahead of its content U+FEFF: ASCII's, which JS `\s` is not. */
const LEADING_ASCII_WHITESPACE = /^[ \t\n\r\f]*/;

/** How many U+FEFFs `text` holds. */
const count_bom = (text: string): number => text.split('\uFEFF').length - 1;

const leading_zwnbsp: DivergencePattern = {
	id: 'leading_zwnbsp',
	description: 'leading content U+FEFF kept behind a BOM; prettier drops it',
	// TypeScript has no such case: U+FEFF is ECMAScript whitespace, which tsv drops too
	languages: ['svelte', 'css'],
	conformance_sections: ['Whitespace: BOM Handling'],
	// The U+FEFF tsv keeps is a semantic char prettier drops. The detect below is byte-exact:
	// the source holds that U+FEFF ahead of its content, tsv lost none of the source's U+FEFFs,
	// and past the BOM tsv writes, the U+FEFF and (Svelte) the line it stands on, ours IS
	// prettier's output past prettier's BOM.
	may_alter_char_frequency: true,
	fixtures: [
		'svelte/syntax/whitespace/leading_zwnbsp_prettier_divergence',
		'css/tokens/whitespace/leading_zwnbsp_prettier_divergence'
	],
	detect(ctx) {
		const BOM = '\uFEFF';
		// ours begins with the load-bearing BOM: a BOM, then the content U+FEFF it protects
		// (`tsv_lang::printing::encode_leading_zwnbsp`)
		if (!ctx.ours.startsWith(BOM + BOM)) return null;
		// the source's own U+FEFF, ahead of its content once its one BOM is read off, so tsv
		// kept a character it was given rather than wrote one
		const source = ctx.source.startsWith(BOM) ? ctx.source.slice(1) : ctx.source;
		const content = source.replace(LEADING_ASCII_WHITESPACE, '');
		if (content[0] !== BOM) return null;
		// and tsv lost none of the source's U+FEFFs, nor wrote one: past the BOM it writes, ours
		// holds as many as the source past its own, wherever the source puts them
		if (count_bom(ctx.ours.slice(1)) !== count_bom(source)) return null;
		// prettier dropped it, keeping at most the BOM ahead of it
		if (ctx.prettier.startsWith(BOM + BOM)) return null;
		const prettier_rest = ctx.prettier.startsWith(BOM) ? ctx.prettier.slice(1) : ctx.prettier;
		// Past the two, nothing else differs: in CSS the U+FEFF leads the first selector's
		// line; in Svelte it is a text node of its own, which stands on its own line ahead of
		// the next sibling.
		const ours_rest = ctx.ours.slice(2);
		const own_line = ctx.language === 'svelte' && ours_rest === `\n${prettier_rest}`;
		if (ours_rest !== prettier_rest && !own_line) return null;
		// every hunk then lies in the lines the leading U+FEFF occupies: ours's first (and the
		// one after it, for its own line), prettier's first
		const last_ours_line = own_line ? 1 : 0;
		const hunk_indices = find_matching_hunks(
			ctx.hunks,
			(h) =>
				(h.ours_range === null || h.ours_range.end <= last_ours_line) &&
				(h.prettier_range === null || h.prettier_range.end === 0)
		);
		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'leading_zwnbsp',
			confidence: 'certain',
			hunk_indices,
			reason: 'leading content U+FEFF kept behind the BOM that protects it; prettier drops it'
		};
	}
};

const self_closing_nonvoid: DivergencePattern = {
	id: 'self_closing_nonvoid',
	description: 'Non-void HTML element self-closing normalization',
	languages: ['svelte'],
	conformance_sections: ['Svelte/HTML'],
	fixtures: [
		'svelte/elements/self_closing_nonvoid_prettier_divergence',
		'svelte/elements/ws_sensitive_self_closing_kinds_prettier_divergence'
	],
	// `<i … />` → `<i …></i>` adds `<`, `/`, `>` and the tag name — real semantic chars.
	// The detect below proves preservation by matching the tag NAME on both sides.
	may_alter_char_frequency: true,
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		// Two directions:
		// 1. Components: ours normalizes <Component></Component> → <Component />
		//    (ours adds self-closing, prettier has explicit close)
		// 2. HTML elements: ours normalizes <div /> → <div></div>
		//    (prettier has self-closing, ours has explicit close)
		//
		// Tag name matching required: a self-closing <Foo /> in one side must
		// have a matching </Foo> in the other side. Without this, wrapping diffs
		// that incidentally contain self-closing components (e.g. <Glyph />) and
		// unrelated close tags (e.g. </ProviderLink>) would false-positive.

		// Multiline elements: /> on its own line, ></tag> on the other
		const self_closing_end = /^\s*\/>\s*$/;
		const explicit_close_end = />\s*<\/[a-zA-Z][\w.-]*>\s*$/;

		// Orphaned hunk patterns: when <div /> → <div></div> has an identical
		// <div></div> between them, the diff algorithm splits the change into
		// two hunks (one remove-only, one add-only). Match these individually.
		const self_closing_nonvoid_tag = /<([a-z][\w.-]*)\s*\/>/; // lowercase = HTML element
		const empty_explicit_close = /<([a-z][\w.-]*)(\s[^>]*)?>(\s*)<\/\1>/; // <tag></tag>

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			// Full-tag: require self-closing <Tag /> on one side and </Tag> on other
			// Covers both directions (components and HTML elements)
			for (const [self_lines, close_lines] of [
				[hunk.added_lines, hunk.removed_lines],
				[hunk.removed_lines, hunk.added_lines]
			]) {
				for (const line of self_lines) {
					const re = /<([a-zA-Z][\w.-]*)[^>]*\/>/g;
					let m;
					while ((m = re.exec(line)) !== null) {
						const tag_name = escape_regex(m[1]);
						if (close_lines.some((l) => new RegExp(`</${tag_name}\\b`).test(l))) {
							return true;
						}
					}
				}
			}
			// Multiline: /> on its own line ↔ ></tag> (inherently paired by position)
			if (
				hunk.removed_lines.some((l) => self_closing_end.test(l)) &&
				hunk.added_lines.some((l) => explicit_close_end.test(l))
			)
				return true;
			if (
				hunk.added_lines.some((l) => self_closing_end.test(l)) &&
				hunk.removed_lines.some((l) => explicit_close_end.test(l))
			)
				return true;
			// Orphaned remove-only: prettier has self-closing non-void HTML that we removed
			if (
				hunk.added_lines.length === 0 &&
				hunk.removed_lines.every((l) => self_closing_nonvoid_tag.test(l))
			)
				return true;
			// Orphaned add-only: we added empty explicit-close HTML that prettier didn't have
			if (
				hunk.removed_lines.length === 0 &&
				hunk.added_lines.every((l) => empty_explicit_close.test(l))
			)
				return true;
			return false;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'self_closing_nonvoid',
				confidence: 'likely',
				hunk_indices,
				reason: 'Non-void HTML element self-closing normalization'
			};
		}
		return null;
	}
};

const attr_value_single_quote: DivergencePattern = {
	id: 'attr_value_single_quote',
	description: 'Attribute / style: / this= value with a literal " kept single-quoted',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Attributes'],
	fixtures: [
		'svelte/attributes/value_double_quote_prettier_divergence',
		'svelte/directives/style/value_double_quote_prettier_divergence',
		'svelte/special_elements/svelte_element_this_double_quote_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		// tsv emits a quoted attribute / `style:` / `this=` value with SINGLE-quote
		// delimiters exactly when the value contains a literal `"` (double quotes
		// cannot hold it — HTML §13.1.2.3); prettier-plugin-svelte re-quotes with `"`
		// and corrupts. The unique fingerprint on OURS is a single-quoted value
		// carrying a `"` — every other value is double-quoted, so this shape appears
		// only for this divergence. Pair it with prettier's double-quoted form of the
		// same attribute name to stay airtight (a JS string in `<script>` never
		// produces the paired prettier form, since prettier also single-quotes it).
		const ours_single_dq = /(?:^|\s)([\w:@.-]+)='[^']*"[^']*'/;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			for (const line of hunk.added_lines) {
				const m = ours_single_dq.exec(line);
				if (!m) continue;
				const name = escape_regex(m[1]);
				const prettier_dq = new RegExp(`${name}="[^"]*"`);
				if (hunk.removed_lines.some((l) => prettier_dq.test(l))) return true;
			}
			return false;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'attr_value_single_quote',
				confidence: 'certain',
				hunk_indices,
				reason: 'Value with a literal " kept single-quoted (prettier corrupts to double quotes)'
			};
		}
		return null;
	}
};

const empty_statement_removal: DivergencePattern = {
	id: 'empty_statement_removal',
	description: 'Standalone empty statement (;) removed',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	// No fixture: both formatters drop a standalone `;` and keep the blank lines around
	// it (`typescript/statements/empty_standalone`). The pattern itself is LIVE (it fires on
	// real corpus files via `--audit-patterns`), so it earns its keep regardless.
	fixtures: [],
	detect(ctx) {
		// Look for hunks where removed lines contain standalone semicolons
		// (not part of for(;;) or other syntax)
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			// Removed lines should have standalone ; that we remove
			const removed_standalone = hunk.removed_lines.some((l) => /^\t*;$/.test(l));
			// Added lines should NOT have standalone ;
			const added_standalone = hunk.added_lines.some((l) => /^\t*;$/.test(l));
			return removed_standalone && !added_standalone;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'empty_statement_removal',
				confidence: 'certain',
				hunk_indices,
				reason: 'Standalone empty statement (;) removed'
			};
		}
		return null;
	}
};

// ─── CSS-specific patterns ──────────────────────────────────────────────────

const css_unit_serialize_case: DivergencePattern = {
	id: 'css_unit_serialize_case',
	description: 'CSS Hz/kHz/Q units serialized lowercase per spec',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: Values'],
	fixtures: ['css/values/units_serialize_case_prettier_divergence'],
	detect(ctx) {
		if (ctx.language !== 'css' && ctx.language !== 'svelte') return null;

		// tsv lowercases EVERY unit to its spec-serialized form; prettier upcases the
		// three units whose canonical serialization is nonetheless lowercase — `5hz`→`5Hz`,
		// `1khz`→`1kHz`, `10q`→`10Q` (CSS Values 4 §6.2/§7.3). A hunk matches only when a
		// removed (prettier) line carries one of the upcased forms AND the added (ours) line
		// is its exact ASCII-case-lowered twin — a pure case swap, so it can never mask a
		// content change, and the reverse direction (ours upcasing) is not matched.
		const prettier_unit = /\d(?:Hz|kHz|Q)\b/;
		const ours_unit = /\d(?:hz|khz|q)\b/;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;
			return hunk.removed_lines.some((removed) => {
				if (!prettier_unit.test(removed)) return false;
				const lowered = removed.toLowerCase();
				return hunk.added_lines.some(
					(added) => ours_unit.test(added) && added.toLowerCase() === lowered
				);
			});
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_unit_serialize_case',
				confidence: 'certain',
				hunk_indices,
				reason: 'CSS Hz/kHz/Q serialized lowercase per spec (CSS Values 4 §6.2/§7.3)'
			};
		}
		return null;
	}
};

const css_atrule_spec_spacing: DivergencePattern = {
	id: 'css_atrule_spec_spacing',
	description: 'CSS at-rule keyword spacing normalized per spec',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: At-Rules'],
	fixtures: [
		'css/at_rules/container_spacing_prettier_divergence',
		'css/at_rules/media_boolean_spacing_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'css' && ctx.language !== 'svelte') return null;

		// Detect missing space before ( after boolean keywords: and(, or(, not(
		// Also detect style( vs style ( in container queries
		const missing_space = /(?:and|or|not|style)\(/;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;

			// Removed lines (prettier) have and( or or( without space
			const removed_missing_space = hunk.removed_lines.some((l) => missing_space.test(l));
			// Added lines (ours) have and ( or or ( with space
			const added_has_space = hunk.added_lines.some((l) => /(?:and|or|not|style) \(/.test(l));

			// Also check the reverse: we normalize spacing where prettier doesn't
			const removed_has_atrule = hunk.removed_lines.some((l) =>
				/@(?:container|media|supports)/.test(l)
			);
			const added_has_atrule = hunk.added_lines.some((l) =>
				/@(?:container|media|supports)/.test(l)
			);

			return (
				(removed_missing_space && added_has_space) ||
				(removed_has_atrule && added_has_atrule && removed_missing_space)
			);
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_atrule_spec_spacing',
				confidence: 'certain',
				hunk_indices,
				reason: 'CSS at-rule keyword spacing normalized per spec (CSS Syntax 3 §4.3.4)'
			};
		}
		return null;
	}
};

const css_atrule_long_wrap: DivergencePattern = {
	id: 'css_atrule_long_wrap',
	description: 'CSS at-rule wraps at print width',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: At-Rules'],
	fixtures: [
		'css/at_rules/container_long_prettier_divergence',
		'css/at_rules/media_long_prettier_divergence',
		'css/at_rules/import_media_query_long_prettier_divergence',
		'css/at_rules/supports_long_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'css' && ctx.language !== 'svelte') return null;

		const atrule_pattern = /@(?:container|media|import|supports)/;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;
			// Prettier has a long at-rule line (> 100 chars) that ours wrapped.
			return long_line_rewrapped(hunk, ctx, {
				line_predicate: (l) => atrule_pattern.test(l)
			});
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_atrule_long_wrap',
				confidence: 'likely',
				hunk_indices,
				reason: 'CSS at-rule wraps at print width'
			};
		}
		return null;
	}
};

const css_atrule_stable_quirk: DivergencePattern = {
	id: 'css_atrule_stable_quirk',
	description: 'CSS at-rule stable quirk (Prettier preserves multiple forms)',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: At-Rules'],
	fixtures: [
		'css/at_rules/scope_complex_prettier_divergence',
		'css/at_rules/scope_selector_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'css' && ctx.language !== 'svelte') return null;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;

			const removed_joined = hunk.removed_lines.join('\n');
			const added_joined = hunk.added_lines.join('\n');

			// @layer with spacing quirks (extra spaces after commas)
			if (/@layer/.test(removed_joined) || /@layer/.test(added_joined)) {
				const removed_extra_spaces = hunk.removed_lines.some(
					(l) => /@layer/.test(l) && /,\s{2,}/.test(l)
				);
				const added_normalized = hunk.added_lines.some(
					(l) => /@layer/.test(l) && /, [^\s]/.test(l)
				);
				if (removed_extra_spaces && added_normalized) return true;
			}

			// @scope with spacing quirks (spaces inside parens, double spaces around
			// to, or a comma/combinator the author wrote tight)
			if (/@scope/.test(removed_joined) || /@scope/.test(added_joined)) {
				// Prettier adds spaces inside scope parens: ( .class ) vs (.class)
				const removed_has_quirk = hunk.removed_lines.some(
					(l) =>
						/@scope/.test(l) &&
						(/\( /.test(l) ||
							/ \)/.test(l) ||
							/\s{2,}to\s{2,}/.test(l) ||
							// tight comma / combinator preserved: (.x,.y), (a>b), (.x)to(.y)
							/,\S/.test(l) ||
							/\S[>+~]\S/.test(l) ||
							/\)to\(/.test(l))
				);
				const added_is_normal = hunk.added_lines.some((l) => /@scope/.test(l));
				if (removed_has_quirk && added_is_normal) return true;
			}

			return false;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_atrule_stable_quirk',
				confidence: 'likely',
				hunk_indices,
				reason: 'CSS at-rule stable quirk (Prettier preserves multiple forms, we normalize)'
			};
		}
		return null;
	}
};

const css_scss_directive_number: DivergencePattern = {
	id: 'css_scss_directive_number',
	description: 'SCSS-directive at-rule prelude numbers preserved verbatim (prettier normalizes)',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: At-Rules'],
	fixtures: ['css/at_rules/scss_directive_number_preserved_prettier_divergence'],
	// Re-spelling a number changes digit counts (`.5` ↔ `0.5`). The detect below carries
	// the matching proof: identical non-numeric skeletons AND equal numeric-token counts,
	// so a number can be re-spelled but never dropped or added.
	may_alter_char_frequency: true,
	detect(ctx) {
		if (ctx.language !== 'css' && ctx.language !== 'svelte') return null;

		// SCSS/Sass directives prettier value-parses (and thus number-normalizes);
		// tsv treats their prelude as an opaque token stream and preserves it.
		const scss_directive =
			/@(?:include|mixin|if|else|for|each|while|debug|function|return|content|define-mixin|add-mixin)\b/;
		// The non-numeric skeleton (strip whitespace + number-format chars) must be
		// identical on both sides AND the numeric-token COUNT must match. The old
		// guard stripped digits/dots before comparing, which made the very thing it
		// was meant to protect — dropped numeric content — invisible (e.g.
		// `width: 100px` vs `width: px` compared skeleton-equal). Counting numeric
		// tokens on each side ensures a dropped (or added) number is caught: the
		// SCSS-number divergence only ever re-spells the SAME count of numbers
		// (`.5`→`0.5`, `1.50`→`1.5`), never drops one.
		const skeleton = (lines: string[]) => lines.join('\n').replace(/[\s\d.]/g, '');
		const number_token = /\d*\.\d+|\d+/g;
		const count_numbers = (lines: string[]) => (lines.join('\n').match(number_token) ?? []).length;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;
			if (hunk.removed_lines.length === 0 || hunk.added_lines.length === 0) return false;
			const joined = `${hunk.removed_lines.join('\n')}\n${hunk.added_lines.join('\n')}`;
			if (!scss_directive.test(joined)) return false;
			if (skeleton(hunk.removed_lines) !== skeleton(hunk.added_lines)) return false;
			// Numeric content may be re-spelled but never dropped/added.
			return count_numbers(hunk.removed_lines) === count_numbers(hunk.added_lines);
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_scss_directive_number',
				confidence: 'likely',
				hunk_indices,
				reason: 'SCSS-directive at-rule prelude preserved verbatim; prettier number-normalizes'
			};
		}
		return null;
	}
};

const css_line_comment_freeze: DivergencePattern = {
	id: 'css_line_comment_freeze',
	description:
		'A `//` inside a function argument list is delimiter content tsv normalizes around; prettier reads it as a loose-mode line comment, throws on the paren it swallowed, and freezes the whole value verbatim',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: Values'],
	fixtures: ['css/values/functions/line_comment_arg_prettier_divergence'],
	// The frozen value keeps its authored number spellings (`.10` where tsv prints `0.1`),
	// so digit counts differ. The detect below carries the same matching proof as
	// css_scss_directive_number: identical non-numeric skeletons AND equal numeric-token
	// counts, so a number can be re-spelled but never dropped or added.
	may_alter_char_frequency: true,
	detect(ctx) {
		if (ctx.language !== 'css' && ctx.language !== 'svelte') return null;

		// The trigger, read on PRETTIER's side (the frozen authoring): a `//` inside an
		// open paren that is not a `url(`. Strings and unquoted `url(…)` groups are
		// blanked first — a `//` inside either is content on both sides (a string is a
		// string, a `<url-token>` is opaque, css-syntax §4.3.6) and never freezes
		// anything. postcss-values-parser's url exemption keys on the lowercase word
		// `url` exactly, so `URL(//x)` DOES freeze; the blanking is case-sensitive to
		// match. What remains must hold a `(` with a `//` before its `)`.
		const blank_opaque = (text: string) =>
			text.replace(/'[^']*'|"[^"]*"/g, "''").replace(/\burl\([^)]*\)/g, 'url()');
		const line_comment_in_parens = /\([^()]*\/\//;
		// Whitespace + number-format chars stripped: the freeze keeps the author's
		// spacing, comma gluing and number spelling, and tsv changes nothing else.
		const skeleton = (lines: string[]) => lines.join('\n').replace(/[\s\d.]/g, '');
		const number_token = /\d*\.\d+|\d+/g;
		const count_numbers = (lines: string[]) => (lines.join('\n').match(number_token) ?? []).length;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;
			if (hunk.removed_lines.length === 0 || hunk.added_lines.length === 0) return false;
			if (!line_comment_in_parens.test(blank_opaque(hunk.removed_lines.join('\n')))) return false;
			if (skeleton(hunk.removed_lines) !== skeleton(hunk.added_lines)) return false;
			// Numeric content may be re-spelled but never dropped/added.
			return count_numbers(hunk.removed_lines) === count_numbers(hunk.added_lines);
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_line_comment_freeze',
				confidence: 'likely',
				hunk_indices,
				reason:
					'a `//` in a function argument list normalized as delimiter content; prettier reads a loose-mode line comment and freezes the value verbatim'
			};
		}
		return null;
	}
};

const css_selector_divergence: DivergencePattern = {
	id: 'css_selector_divergence',
	description: 'CSS selector formatting divergence',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: Selectors'],
	fixtures: [
		'css/selectors/combinators/column_prettier_divergence',
		'css/selectors/pseudo_class/nth_child_prettier_divergence',
		'css/selectors/pseudo_class/compound_args_indent_long_prettier_divergence',
		'css/selectors/pseudo_class/nested_where_is_long_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'css' && ctx.language !== 'svelte') return null;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;

			// Pseudo-args indent: tsv keys the extra indent on a real combinator, not
			// prettier's `nodes.length > 2` count, so a nested pseudo's argument list
			// (`:is(…)` inside `:where(…)`) sits one level shallower — a pure re-indent.
			if (is_pure_selector_reindent(hunk)) return true;

			// Column combinator: || with/without spaces in CSS selectors
			const removed_has_compact = hunk.removed_lines.some((l) => /\w\|\|\w/.test(l) && /{/.test(l));
			const added_has_spaced = hunk.added_lines.some((l) => /\w \|\| \w/.test(l) && /{/.test(l));
			if (removed_has_compact && added_has_spaced) return true;

			// nth-child An+B normalization: spacing differences around operators
			const nth_pattern = /:nth-(?:child|last-child|of-type|last-of-type)\(/;
			const removed_has_nth = hunk.removed_lines.some((l) => nth_pattern.test(l));
			const added_has_nth = hunk.added_lines.some((l) => nth_pattern.test(l));
			if (removed_has_nth && added_has_nth) {
				// Check for spacing difference in the An+B expression
				const removed_nth_content = hunk.removed_lines.filter((l) => nth_pattern.test(l));
				const added_nth_content = hunk.added_lines.filter((l) => nth_pattern.test(l));
				if (
					removed_nth_content.length > 0 &&
					added_nth_content.length > 0 &&
					removed_nth_content.some(
						(l, i) =>
							added_nth_content[i] &&
							l.replace(/\s+/g, '') === added_nth_content[i].replace(/\s+/g, '')
					)
				) {
					return true;
				}
			}

			return false;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_selector_divergence',
				confidence: 'likely',
				hunk_indices,
				reason: 'CSS selector formatting divergence'
			};
		}
		return null;
	}
};

const css_comment_stable_quirk: DivergencePattern = {
	id: 'css_comment_stable_quirk',
	description: 'CSS comment position stable quirk (Prettier preserves multiple forms)',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: Comments'],
	fixtures: [
		'css/tokens/comments/atrule_before_opening_brace_prettier_divergence',
		'css/tokens/comments/atrule_in_prelude_prettier_divergence',
		'css/tokens/comments/in_property_value_after_colon_prettier_divergence',
		'css/tokens/comments/in_property_value_before_colon_prettier_divergence',
		'css/tokens/comments/media_list_prettier_divergence',
		'css/tokens/comments/media_long_prettier_divergence',
		'css/tokens/comments/selector_before_opening_brace_prettier_divergence',
		'css/tokens/comments/selector_list_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'css' && ctx.language !== 'svelte') return null;

		const comment_pattern = /\/\*.*?\*\/|\/\*|\*\//;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;

			// Both sides have CSS comments, but position/spacing differs
			const added_has_comment = hunk.added_lines.some((l) => comment_pattern.test(l));
			const removed_has_comment = hunk.removed_lines.some((l) => comment_pattern.test(l));

			if (!added_has_comment && !removed_has_comment) return false;

			// Extract comment text from both sides and verify content is the same
			// (only position/spacing should differ, not content)
			const single_line_comment = /\/\*(.*?)\*\//;
			const added_comment_texts = hunk.added_lines
				.filter((l) => comment_pattern.test(l))
				.map((l) => {
					const m = l.match(single_line_comment);
					return m ? m[1].trim() : '';
				});
			const removed_comment_texts = hunk.removed_lines
				.filter((l) => comment_pattern.test(l))
				.map((l) => {
					const m = l.match(single_line_comment);
					return m ? m[1].trim() : '';
				});

			// Comment content should be the same - only position differs
			if (added_comment_texts.length === 0 && removed_comment_texts.length === 0) return false;

			// If one side has comment and other doesn't, verify the comment text
			// exists in the other side's full output (it was moved, not incidentally included).
			// Require minimum text length to avoid short strings matching accidentally.
			if (added_has_comment && !removed_has_comment) {
				const texts = added_comment_texts.filter((t) => t.length >= 2);
				return texts.length > 0 && texts.some((t) => comment_exists_in_output(ctx.prettier, t));
			}
			if (removed_has_comment && !added_has_comment) {
				const texts = removed_comment_texts.filter((t) => t.length >= 2);
				return texts.length > 0 && texts.some((t) => comment_exists_in_output(ctx.ours, t));
			}

			// Both have comments - verify same content, different position
			if (added_comment_texts.length > 0 && removed_comment_texts.length > 0) {
				const added_set = new Set(added_comment_texts);
				const removed_set = new Set(removed_comment_texts);
				// At least some comment content overlaps
				const has_overlap = [...added_set].some((t) => removed_set.has(t));
				if (has_overlap) {
					// Lines differ (position change)
					const added_comment_lines = hunk.added_lines.filter((l) => comment_pattern.test(l));
					const removed_comment_lines = hunk.removed_lines.filter((l) => comment_pattern.test(l));
					return added_comment_lines.some((l, i) => l !== removed_comment_lines[i]);
				}
			}

			return false;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_comment_stable_quirk',
				confidence: 'likely',
				hunk_indices,
				reason: 'CSS comment position stable quirk (we normalize)'
			};
		}
		return null;
	}
};

// ─── Feature-specific patterns ──────────────────────────────────────────────

const template_literal_width: DivergencePattern = {
	id: 'template_literal_width',
	description: 'Template literal interpolation breaks to respect print width',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript: Template Literals'],
	fixtures: [
		'typescript/expressions/literals/template/interpolation_nested_template_prettier_divergence',
		'typescript/types/template_literal_type_long_prettier_divergence'
		// TODO: `template_literal_type_conditional_long` was listed here but the
		// break markers below (`${` at EOL, `}\`` at line start) don't describe its
		// shape — the conditional type breaks at `?`/`:` INSIDE the interpolation.
		// `fill_101_boundary` claims it today; a marker for that shape would be the
		// real fix, but it must not swallow ordinary ternary breaks.
	],
	detect(ctx) {
		// Template literal break patterns — we break inside ${...} to respect print width.
		// Detect by looking for lines that END with ${ (the break point) or start with }`
		// (closing after break). Must use end-of-line anchor to avoid matching inline ${expr}
		// which appears in both our output and prettier's output.
		const break_after_dollar_brace = /\$\{\s*$/;
		const closing_brace_backtick = /^\t+\}\`/;

		// Simple expression on its own line: identifier or member chain (a.b.c, a?.b)
		// These are expressions Prettier atomizes (pre-renders at infinite width).
		const simple_expr_line = /^\t+(\w+(?:[.?]+\w+)*)\s*$/;

		// Nested-template shape: an interpolation `${` that opens a template or
		// array literal (a backtick appears before the interpolation closes), e.g.
		// `${[` … `` ` `` …  or `` ${` ``. Prettier keeps the whole nested construct
		// inline (overflowing print width); ours breaks the inner bracket. This is
		// NOT a plain `${expr}` (where no backtick precedes the closing `}`), so it
		// does not match the end-of-line `${` / `}`` break markers Case 1/2 key on.
		const nested_template_interpolation = /\$\{[^`}]*`/;

		// Case 4's own closer: `}`, then anything but a backtick or `$`, then the backtick
		// (`})\`;`). Deliberately NOT `closing_brace_backtick` widened — Cases 1/2 read that
		// one, and widened it would let Case 1 claim any `}, \`…\`` line beside a wide
		// prettier line.
		const glued_close_brace_backtick = /^\t+\}[^`$]*`/;
		// A template literal TYPE's head: a `type` alias or an `interface`.
		const type_declaration_head =
			/^\s*(?:export\s+)?(?:declare\s+)?(?:type\s+[\w$]+(?:\s*<[^=]*>)?\s*=|interface\s+[\w$])/;

		const prettier_lines = ctx.prettier_lines!;
		const ours_lines = ctx.ours_lines!;

		// Case 4 (§Template-literal types, the authored-union form): the interpolation
		// already breaks after `${` on both sides — prettier breaks a union the author wrote
		// with a line break inside it and glues `}` to its last member, tsv puts `}` on its
		// own line.
		// One prettier line becomes two ours lines and nothing else moves: the line
		// above (the `${` line, context on both sides) plus the flat closer would overrun
		// the width, ours holds it, and the template is a TYPE — the same `}` in a value
		// template is no divergence.
		const glued_type_close = (hunk: DiffHunk): boolean => {
			if (!hunk.ours_range || !hunk.prettier_range) return false;
			if (hunk.removed_lines.length !== 1 || hunk.added_lines.length !== 2) return false;
			const [first, closer] = hunk.added_lines;
			const removed = hunk.removed_lines[0];
			if (!glued_close_brace_backtick.test(closer)) return false;
			if (first.trim() + closer.trim() !== removed.trim()) return false;
			if (!ours_holds_print_width(hunk)) return false;
			const head_at = hunk.ours_range.start - 1;
			const head = ours_lines[head_at];
			if (head === undefined || head !== prettier_lines[hunk.prettier_range.start - 1])
				return false;
			if (!break_after_dollar_brace.test(head)) return false;
			if (leading_ws(closer) !== leading_ws(head)) return false;
			if (visual_width(head.trimEnd() + removed.trim()) <= PRINT_WIDTH) return false;
			if (type_declaration_head.test(head)) return true;
			const indent = leading_ws(head).length;
			for (let l = head_at - 1; l >= 0; l--) {
				const line = ours_lines[l];
				if (line.trim() === '' || leading_ws(line).length >= indent) continue;
				return type_declaration_head.test(line);
			}
			return false;
		};

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const added_has_break = hunk.added_lines.some(
				(l) => break_after_dollar_brace.test(l) || closing_brace_backtick.test(l)
			);
			const removed_has_break = hunk.removed_lines.some(
				(l) => break_after_dollar_brace.test(l) || closing_brace_backtick.test(l)
			);

			// Case 1: Only our side has template breaks — verify the break is
			// plausibly width-motivated by checking that prettier's corresponding
			// line is near print width (>80 chars). Without this, a bug that
			// incorrectly breaks a short template literal would be claimed.
			if (added_has_break && !removed_has_break) {
				const p_lines = prettier_lines_in_hunk(prettier_lines, hunk);
				return p_lines.some((l) => visual_width(l) > 80);
			}

			// Case 2: Both sides break at ${} boundaries, but at different interpolations.
			// Prettier atomizes simple expressions (Identifier, MemberExpression) so they
			// stay inline, then breaks at a different ${} if needed. We break the simple
			// expression instead (or vice versa — either side can have the simple expression
			// broken). Detect by finding isolated simple expressions on one side that appear
			// inline as ${expr} on the other side.
			if (added_has_break && removed_has_break) {
				// Check ours→prettier: simple expr in added, inline in removed
				for (const line of hunk.added_lines) {
					const m = simple_expr_line.exec(line);
					if (m) {
						const expr = m[1];
						if (hunk.removed_lines.some((l) => l.includes(`\${${expr}}`))) {
							return true;
						}
					}
				}
				// Check prettier→ours: simple expr in removed, inline in added
				for (const line of hunk.removed_lines) {
					const m = simple_expr_line.exec(line);
					if (m) {
						const expr = m[1];
						if (hunk.added_lines.some((l) => l.includes(`\${${expr}}`))) {
							return true;
						}
					}
				}
			}

			// Case 3: Nested template / array inside an interpolation. Prettier keeps
			// the nested `${[`…`]}` (or `` ${`…` `` ) construct inline past print
			// width; ours breaks the inner bracket. The end-of-line `${` / `}`` markers
			// never appear here, so reuse the shared `long_line_rewrapped` shape —
			// which carries the ours-side re-wrap guard (every ours line holds print
			// width, a script region having no atom licence) — keyed on a prettier line
			// exhibiting the nested-template interpolation. Without the re-wrap guard, a
			// bug that mangled a wide nested-template line in place would be claimed
			// purely from its width.
			if (
				long_line_rewrapped(hunk, ctx, {
					line_predicate: (l) => nested_template_interpolation.test(l)
				})
			) {
				return true;
			}

			return glued_type_close(hunk);
		});

		if (hunk_indices.length > 0 && ctx.source.includes('${')) {
			return {
				pattern: 'template_literal_width',
				confidence: 'likely',
				hunk_indices,
				reason: 'Template interpolation breaks to respect print width'
			};
		}
		return null;
	}
};

const block_expression_logical: DivergencePattern = {
	id: 'block_expression_logical',
	description: 'Block expression logical operators wrap to respect print width',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Blocks'],
	// TODO: no fixture. `last_block` moved to `svelte_boundary_ws_trim`, which is
	// the divergence it actually pins (block-boundary space glue); this pattern
	// keys on a leading `&&`/`||`, which that fixture has none of.
	fixtures: [],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		// Look for && or || at start of line in added hunk lines (we break)
		// but not in removed lines (prettier keeps inline)
		const block_operator_break = /^\t+(?:&&|\|\|)/;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			return (
				hunk.added_lines.some((l) => block_operator_break.test(l)) &&
				!hunk.removed_lines.some((l) => block_operator_break.test(l))
			);
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'block_expression_logical',
				confidence: 'likely',
				hunk_indices,
				reason: 'Logical expression in block condition broken to respect print width'
			};
		}
		return null;
	}
};

const member_expression_call: DivergencePattern = {
	id: 'member_expression_call',
	description: 'Member expression in call args breaks differently',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: ['typescript/modules/imports/path_calls_long_prettier_divergence'],
	detect(ctx) {
		const module_patterns = /(?:require\.resolve(?:\.paths)?|import\.meta\.resolve)\(/;

		// The hunk alone is the gate, never `ctx.source`: a source that already spells
		// prettier's chain break (`import.meta⏎.resolve(`) never holds the call whole.
		//
		// Ours-side evidence guard. The documented divergence is: ours expands the
		// call args (extra lines) while prettier breaks at the member chain. Bare
		// substring presence is NOT enough — a real bug on a line that merely
		// contains `require.resolve(` would otherwise be claimed. Require:
		//   1. The module pattern appears in OURS' added lines — the divergent break
		//      is in our output, not merely somewhere in the prettier side.
		//   2. Ours genuinely re-wrapped (more added than removed lines). A hunk
		//      where ours collapsed onto fewer lines, or where the pattern only
		//      shows up on prettier's removed side, is not this divergence.
		//   3. The hunk moved only whitespace outside strings: the two layouts of one
		//      call hold the same tokens, so a dropped argument or comma, or a re-spaced
		//      string argument, is never this divergence.
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const ours_has_module_break = hunk.added_lines.some((l) => module_patterns.test(l));
			if (!ours_has_module_break) return false;
			if (hunk.added_lines.length <= hunk.removed_lines.length) return false;
			return (
				strip_ws_outside_strings(hunk.removed_lines.join('\n')) ===
				strip_ws_outside_strings(hunk.added_lines.join('\n'))
			);
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'member_expression_call',
				confidence: 'possible',
				hunk_indices,
				reason: 'Member expression in call args breaks differently'
			};
		}
		return null;
	}
};

const member_chain_hug_convergence: DivergencePattern = {
	id: 'member_chain_hug_convergence',
	description:
		'Member-chain wide-last-argument hug printed in one pass (prettier reaches the same form on its second)',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: [
		'typescript/expressions/calls/chained/last_arg_hug_convergence_long_prettier_divergence'
	],
	detect(ctx) {
		// Prettier's single pass breaks the chain (its non-idempotent intermediate);
		// tsv prints prettier's own settled second pass: the chain flat with the last
		// call's object-rooted argument hugging. The match is a byte-precise
		// pure-reflow proof, so a real bug cannot ride it:
		//   1. prettier's side opens with a chain head plus >=1 member lines
		//      (trimmed lines starting with `.` / `?.`), the last opening the
		//      argument;
		//   2. ours' first line is EXACTLY those lines' trims joined (the flat
		//      chain — member joins are space-free);
		//   3. every remaining line is identical except prettier's carries exactly
		//      one extra tab (the broken chain's indent level).
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const removed = hunk.removed_lines;
			const added = hunk.added_lines;
			if (removed.length < 3 || added.length < 2) return false;
			let k = 1;
			while (k < removed.length && /^[?.]/.test(removed[k].trimStart())) k++;
			if (k < 2 || k >= removed.length) return false;
			const joined = removed
				.slice(0, k)
				.map((l) => l.trim())
				.join('');
			if (added[0].trim() !== joined) return false;
			const rest_removed = removed.slice(k);
			const rest_added = added.slice(1);
			if (rest_removed.length !== rest_added.length) return false;
			return rest_removed.every((l, i) => l === '\t' + rest_added[i]);
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'member_chain_hug_convergence',
				confidence: 'certain',
				hunk_indices,
				reason: 'Member chain collapsed to the hug prettier itself converges to on a second pass'
			};
		}
		return null;
	}
};

const nullable_union_type_argument: DivergencePattern = {
	id: 'nullable_union_type_argument',
	description:
		'Nullable union type argument: tsv breaks inside the `<>` where prettier overflows, and keeps a member with breakable type arguments whole',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: [
		'typescript/declarations/function/return_type_generic_union_long_prettier_divergence',
		'typescript/types/type_argument_nullable_union_annotation_long_prettier_divergence',
		'typescript/types/type_argument_nested_nullable_union_long_prettier_divergence'
	],
	detect(ctx) {
		// Prettier keeps a lone type argument that is one object-like type united only with
		// `null` / `void` (either order) unbreakable. Two shapes:
		// - where nothing before it can break, prettier's line runs past 100 and ours broke
		//   inside the `<>`;
		// - when the member's own type arguments can break, prettier breaks inside them
		//   (`Map<⏎…⏎> | null>`) while ours keeps the member whole on one line.
		const union_in_generic = /[<>].*(?:\|\s*(?:null|void)\b|\b(?:null|void)\s*\|)/;
		const prettier_inner_close = /^\s*>\s*\|\s*(?:null|void)\b/;
		const ours_member_whole =
			/\w<[^<>]*>\s*\|\s*(?:null|void)\b|\b(?:null|void)\s*\|\s*\w+<[^<>]*>/;

		const hunk_indices = find_matching_hunks(
			ctx.hunks,
			(hunk) =>
				long_line_rewrapped(hunk, ctx, {
					line_predicate: (l) => union_in_generic.test(l)
				}) ||
				(prettier_lines_in_hunk(ctx.prettier_lines!, hunk).some((l) =>
					prettier_inner_close.test(l)
				) &&
					ours_lines_in_hunk(ctx.ours_lines!, hunk).some((l) => ours_member_whole.test(l)) &&
					ours_spent_every_break(hunk, overrun_regime(hunk, ctx)))
		);

		if (hunk_indices.length > 0) {
			return {
				pattern: 'nullable_union_type_argument',
				confidence: 'likely',
				hunk_indices,
				reason: 'Nullable union type argument breaks inside the `<>` or keeps its member whole'
			};
		}
		return null;
	}
};

const non_null_paren_base: DivergencePattern = {
	id: 'non_null_paren_base',
	description:
		'Non-null assertion on a parenthesized base: tsv hangs the outer parens, prettier hugs the inner call',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: ['typescript/expressions/member/non_null_paren_base_long_prettier_divergence'],
	detect(ctx) {
		// Prettier hugs the inner call under a non-null assertion: the base's two
		// closing parens collapse onto one line right before `!`, e.g. `))!.ok`.
		const prettier_hugs = /\)\)!\??\./;
		// tsv hangs the outer parens: the inner `)` lands on its own line, then a
		// line that begins with `)!.member` (single close, then the non-null member).
		const ours_hangs = /^\s*\)!\??\./;

		const hunk_indices = find_matching_hunks(
			ctx.hunks,
			(hunk) =>
				hunk.removed_lines.some((l) => prettier_hugs.test(l)) &&
				hunk.added_lines.some((l) => ours_hangs.test(l))
		);

		if (hunk_indices.length > 0) {
			return {
				pattern: 'non_null_paren_base',
				confidence: 'likely',
				hunk_indices,
				reason:
					'Non-null assertion on a parenthesized base: tsv hangs the outer parens, prettier hugs the inner call'
			};
		}
		return null;
	}
};

/** The broken pair's closing line opens its call: `)(`, `)<T>(`, `)?.(`. */
const nested_await_call_close = /^\)(<[^>]*>)?(\?\.)?\(/;

/**
 * Fold every innermost `await (`⏎`await …`⏎`)…` triple in `lines` onto one line, innermost
 * first, so nested triples fold too. The closing line must sit at the opening line's
 * indent and call the pair, and the operand line must sit deeper: the shape prettier's broken
 * callee pair has. A member object (`await (await w()).x`) is not the cataloged shape.
 * Returns `null` when nothing folds.
 */
function fold_nested_await_callee(lines: readonly string[]): string[] | null {
	const out = [...lines];
	let folded = false;
	for (let i = 0; i + 2 < out.length;) {
		const open = out[i]!;
		const operand = out[i + 1]!;
		const close = out[i + 2]!;
		const indent = leading_ws(open);
		if (
			/(^|[^\w$])await \($/.test(open) &&
			leading_ws(operand).length > indent.length &&
			operand.trimStart().startsWith('await ') &&
			leading_ws(close) === indent &&
			nested_await_call_close.test(close.trimStart())
		) {
			out.splice(i, 3, open + operand.trim() + close.trim());
			folded = true;
			i = Math.max(0, i - 1);
		} else {
			i++;
		}
	}
	return folded ? out : null;
}

/**
 * Ours' opening line of a nested-`await` callee pair whose argument list broke:
 * `…await (await …)(`.
 */
const nested_await_args_open = /(^|[^\w$])await \(await .*\)\)(<[^>]*>)?(\?\.)?\($/;

/**
 * Fold ours' broken argument list after a glued nested-`await` callee pair back onto its line
 * (`await (await w())(⏎\ta,⏎\tb⏎);` → `await (await w())(a, b);`): one argument per line one
 * indent deeper, each but the last ending in `,`, closed at the opener's indent. Folded only
 * where the joined line overruns the print width, so the break was owed — a list broken while
 * the call fits is not the cataloged shape. Returns `null` when nothing folds.
 */
function fold_nested_await_called_args(lines: readonly string[]): string[] | null {
	const out = [...lines];
	let folded = false;
	for (let i = 0; i < out.length; i++) {
		const open = out[i]!;
		if (!nested_await_args_open.test(open)) continue;
		const indent = leading_ws(open);
		const args: string[] = [];
		let j = i + 1;
		while (j < out.length && leading_ws(out[j]!).length > indent.length) {
			args.push(out[j]!.trim());
			j++;
		}
		const close = out[j];
		if (
			args.length === 0 ||
			close === undefined ||
			leading_ws(close) !== indent ||
			!close.trimStart().startsWith(')') ||
			!args.every((arg, k) => k < args.length - 1 === arg.endsWith(','))
		) {
			continue;
		}
		const joined = open + args.join(' ') + close.trim();
		if (visual_width(joined) <= PRINT_WIDTH) continue;
		out.splice(i, j - i + 1, joined);
		folded = true;
	}
	return folded ? out : null;
}

/**
 * An `await` called through a parenthesized `await` (`await (await w())()`): tsv keeps the
 * pair on one line while it fits; prettier breaks it open wherever no group encloses the
 * statement (`print/await-expression.js` leaves its softlines ungrouped). Called with
 * arguments past the print width, tsv keeps the pair glued and breaks the argument list where
 * prettier breaks the pair ([`fold_nested_await_called_args`] folds ours' side back).
 *
 * Byte guard: prettier's lines, each broken pair folded back onto its line, must equal ours
 * exactly (ours' broken argument list folded too) — so a hunk where anything else moved is
 * not claimed.
 */
const nested_await_callee: DivergencePattern = {
	id: 'nested_await_callee',
	description:
		'Nested `await` callee: tsv keeps `await (await w())()` on one line, prettier breaks the pair open',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: ['typescript/expressions/await_yield/nested_await_callee_prettier_divergence'],
	detect(ctx) {
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const folded = fold_nested_await_callee(hunk.removed_lines);
			const ours = fold_nested_await_called_args(hunk.added_lines) ?? hunk.added_lines;
			return (
				ours_holds_print_width(hunk) &&
				folded !== null &&
				folded.length === ours.length &&
				folded.every((line, i) => line === ours[i])
			);
		});
		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'nested_await_callee',
			confidence: 'certain',
			hunk_indices,
			reason: 'Nested `await` callee kept on one line (prettier breaks the pair open)'
		};
	}
};

/** Prettier's broken tail operator line: `}) ??` / `}) ||` closing a broken head. */
const mixed_logical_head_close = /^\s*\}\) (\?\?|\|\|)$/;
/** The lone tail operand that closes the pair: `false);`, `false) &&`, `[])`. */
const mixed_logical_tail = /^[^\s()]+\)+(;|,| &&| \|\|| \?\?)?$/;

/**
 * A parenthesized `??` / `||` pair under a logical chain, whose head ends on a forced break
 * (`(list.some((x) => {…}) ?? false)`): tsv keeps the tail on the head's closing line;
 * prettier breaks before it (`print/binaryish.js` groups the tail only when
 * `parent.type !== node.type`).
 *
 * Byte guard: every prettier `}) ??`⏎`false)` pair joined with one space must equal ours
 * exactly — a pair with more than one tail operand breaks in both formatters, so it never
 * yields such a hunk.
 */
const mixed_logical_tail_glued: DivergencePattern = {
	id: 'mixed_logical_tail_glued',
	description:
		'Mixed logical operand with a broken head: tsv glues `}) ?? false)`, prettier breaks before the tail',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: ['typescript/expressions/logical/paren_mixed_operand_broken_head_prettier_divergence'],
	detect(ctx) {
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const removed = hunk.removed_lines;
			const added = hunk.added_lines;
			if (removed.length !== 2 * added.length || !ours_holds_print_width(hunk)) return false;
			return added.every((line, i) => {
				const head = removed[2 * i]!;
				const tail = removed[2 * i + 1]!;
				return (
					mixed_logical_head_close.test(head) &&
					leading_ws(tail).length > leading_ws(head).length &&
					mixed_logical_tail.test(tail.trim()) &&
					line === head + ' ' + tail.trim()
				);
			});
		});
		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'mixed_logical_tail_glued',
			confidence: 'certain',
			hunk_indices,
			reason: 'Mixed logical operand tail glued to its broken head (prettier breaks before it)'
		};
	}
};

// ─── Svelte-specific patterns ───────────────────────────────────────────────

/**
 * The doc's own enumeration is the element set: prettier-plugin-svelte's blockElements
 * list carries `details`/`li` but omits `summary`, whose every UA rule is block-level
 * (conformance_prettier_svelte.md §Svelte: Elements). tsv classifies it as block, so its
 * content — and its FOLLOWING sibling, which as an inline element would hug the closing
 * tag in the surrounding fill — lays out on its own line where prettier keeps the inline
 * form.
 */
const spec_block_close = /<\/summary/;
const spec_block_close_own_line = /^\s*<\/summary>/;
const spec_block_open = /<summary[\s>]/;
const spec_block_hugs_close = />[^<\n]*<\/summary/;

const spec_block_elements: DivergencePattern = {
	id: 'spec_block_elements',
	description:
		'<summary> treated as a block element (spec-compliant; prettier-plugin-svelte omits it from its blockElements list)',
	languages: ['svelte'],
	conformance_sections: ['Svelte/HTML'],
	fixtures: ['svelte/elements/summary_block_prettier_divergence'],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		// Look for hunks involving those elements where prettier hugs content
		// (inline formatting) and we expand it (block formatting)
		const ours_lines = ctx.ours_lines!;
		const prettier_lines = ctx.prettier_lines!;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			// Check for a close tag in removed lines (prettier hugs: content</summary on the
			// same line, with > possibly on next line — or a sibling glued after
			// </summary> on the same line)
			const removed_has_close = hunk.removed_lines.some((l) => spec_block_close.test(l));
			// Check for a close tag on added lines on its own line (we expand: block formatting)
			const added_has_close = hunk.added_lines.some((l) => spec_block_close_own_line.test(l));

			if (removed_has_close || added_has_close) return true;

			// Also check context: an open tag in surrounding lines
			const o_lines = ours_lines_in_hunk(ours_lines, hunk);
			const p_lines = prettier_lines_in_hunk(prettier_lines, hunk);
			const context_lines = hunk.lines.filter((l) => l.type === 'same').map((l) => l.line);
			const all_lines = [...o_lines, ...p_lines, ...context_lines];
			const has_element = all_lines.some((l) => spec_block_open.test(l));

			if (!has_element) return false;

			// Prettier hugs: >{content} on same line as attribute
			const removed_hugs = hunk.removed_lines.some((l) => spec_block_hugs_close.test(l));
			// We expand: > on own line
			const added_breaks_gt = hunk.added_lines.some((l) => /^\t*>$/.test(l));

			return removed_hugs || added_breaks_gt;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'spec_block_elements',
				confidence: 'certain',
				hunk_indices,
				reason: '<summary> treated as block element (prettier treats as inline)'
			};
		}
		return null;
	}
};

const inline_content_hug: DivergencePattern = {
	id: 'inline_content_hug',
	description:
		"tsv keeps an element's content, holding an expression tag, on the opening tag's line where prettier ends a line on a `>` and opens the content below it",
	languages: ['svelte'],
	conformance_sections: ['Svelte/HTML'],
	// No fixture of its own: both formatters lay a lone element's overflowing content out
	// block-style. What it explains in the corpus is a short element tsv gives a line of
	// its own with its content inline (`<td>text <code>{x}</code></td>`), where prettier
	// leaves the opening tag at the end of the previous line and opens the content below
	// it — the glued `</td><td` pair in a `<tr>` authored with dangled delimiters. The
	// predicate is loose (an ours line with `>…{` plus a prettier line ending in `>`),
	// which is why it lists no fixtures and claims only `likely`.
	fixtures: [],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		// For each hunk, check if removed lines show tag breaks (prettier breaks tag)
		// while added lines show >{ hugging (we hug content)
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const added_joined = hunk.added_lines.join('\n');
			const removed_joined = hunk.removed_lines.join('\n');

			// Our added lines hug: >{ or > followed by content
			const ours_hugs = />\{/.test(added_joined) || />[^<\n]+\{/.test(added_joined);
			// Prettier removed lines show tag break:
			//   - > alone on a line (tag break with content on next line)
			//   - >content on a line (tag break with content on same line, e.g. <small\n\t>text{expr})
			//   - removed content ending with > (tag with > at end of line)
			// Exclude closing tags (>/) to avoid matching </tag>
			const prettier_breaks =
				hunk.removed_lines.some((l) => /^\s*>(?!\/)/.test(l)) || />\s*$/.test(removed_joined);

			return ours_hugs && prettier_breaks;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'inline_content_hug',
				confidence: 'likely',
				hunk_indices,
				reason:
					"element content kept on the opening tag's line; prettier ends a line on the `>` and opens the content below it"
			};
		}
		return null;
	}
};

const fill_after_inline: DivergencePattern = {
	id: 'fill_after_inline',
	description: 'Text after inline element breaks at print width',
	languages: ['svelte'],
	conformance_sections: ['Svelte/HTML'],
	// The committed fill-after-inline fixtures carry the trailing text (and the
	// over-width line) AFTER the inline element's closing tag, with the close tag
	// itself on a separate line — so the long re-wrapped line never contains an
	// inline close tag. That generic "prettier fills past print width, we break"
	// shape is owned by `fill_101_boundary` (which detects them). This detector
	// keys on an inline close tag ON the long line; keeping that predicate intact
	// is what distinguishes it from the broad boundary case, so those fixtures
	// belong to `fill_101_boundary`.
	fixtures: [],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		const inline_close_tag =
			/<\/(?:span|a|strong|em|code|b|i|small|abbr|sub|sup|mark|cite|q|time|data|kbd|samp|var|dfn|ins|del|u|s)>/;

		// Check each hunk for prettier lines with long inline element lines.
		// Ours-side evidence guard (shared shape): a long prettier line with an
		// inline close tag is not enough — require that ours spent every break it had.
		// Without this, a bug where ours emits the same long line (no legitimate fill
		// break) would be claimed solely from prettier's width.
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) =>
			long_line_rewrapped(hunk, ctx, {
				line_predicate: (l) => inline_close_tag.test(l)
			})
		);

		if (hunk_indices.length > 0) {
			return {
				pattern: 'fill_after_inline',
				confidence: 'likely',
				hunk_indices,
				reason: 'Text after inline element breaks at print width'
			};
		}
		return null;
	}
};

const comment_preserved: DivergencePattern = {
	id: 'comment_preserved',
	description: 'We preserve a comment inside {…}/a tag that Prettier drops',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Attributes', 'Svelte: Elements'],
	// Keeping content prettier drops means ours has MORE semantic chars, by design. The
	// detect below requires the comment text to actually appear in our output.
	may_alter_char_frequency: true,
	fixtures: [
		'svelte/syntax/comments/expr_trailing_prettier_divergence',
		'svelte/syntax/comments/expr_trailing_line_prettier_divergence',
		'svelte/tags/debug/debug_comment_prettier_divergence',
		'svelte/tags/debug/debug_comma_comment_prettier_divergence',
		// Multi-line block comments — the shape the per-line pass cannot see, so these
		// pin the joined path specifically.
		'svelte/tags/debug/debug_multiline_comment_prettier_divergence',
		'svelte/expression_tag/paren_multiline_comment_prettier_divergence',
		'svelte/tags/html_render_paren_multiline_comment_prettier_divergence',
		'svelte/directives/value_paren_multiline_comment_prettier_divergence',
		'svelte/attributes/attach_spread_paren_multiline_comment_prettier_divergence'
	],
	// The "we preserve / Prettier DROPS a comment" family (◆content_preservation).
	// `comment_position` deliberately can't claim these — its content guard requires
	// the comment in BOTH outputs, and a dropped comment is absent from prettier's —
	// so this dedicated detector keys on the opposite, safe signal.
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		// Strip JS/Svelte comments + all whitespace, leaving only code glyphs — so
		// two lines that differ ONLY by a comment (and its reflow) compare equal.
		const strip_code = (s: string): string =>
			s
				.replace(/\/\*[\s\S]*?\*\//g, '')
				.replace(/\/\/[^\n]*/g, '')
				.replace(/\s+/g, '');
		const has_comment = (s: string): boolean => /\/\*[\s\S]*?\*\/|\/\//.test(s);

		// Claim a hunk where an OURS (added) line carries a comment and, with the
		// comment stripped, reproduces a PRETTIER (removed) line's code — directly,
		// or once the `}` prettier reflowed onto that line is rejoined from the next
		// ours line (the `{expr // c⏎}` line-comment form). DIRECTIONAL BY
		// CONSTRUCTION: the signal is a comment on the OURS side, so it can never
		// fire on an ours-side DROP (that has the comment on the prettier/removed
		// side) — a data-loss is never masked as `known`, and `safety.ts` guards
		// real char-loss independently.
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const removed_code = hunk.removed_lines.filter((p) => !has_comment(p)).map(strip_code);
			const added = hunk.added_lines;
			for (let i = 0; i < added.length; i++) {
				const a = added[i];
				if (!has_comment(a)) continue;
				const a_code = strip_code(a);
				if (a_code === '') continue;
				const a_joined = a_code + (i + 1 < added.length ? strip_code(added[i + 1]) : '');
				if (removed_code.some((p) => p === a_code || p === a_joined)) return true;
			}

			// A comment prettier dropped may span SEVERAL of our lines, and then no
			// single line carries a strippable `/* … */` at all — the opener sits on
			// one line and the closer on the next, so the per-line pass above sees
			// `{@debug /* c` and ` */ x}`, neither of which strips to anything. Join
			// the whole hunk per side and compare once: the comment is then complete
			// and strips cleanly.
			//
			// Prettier's side must carry NO comment, which is what makes this a DROP
			// rather than a relocation — the per-line pass gets that guard for free by
			// filtering commented lines out of `removed_code`, and joining loses it.
			// Without it the joined compare also matches a comment prettier MOVED (both
			// sides hold it, so the stripped code is equal either way) — e.g. an indexed
			// access where prettier hoists the comment out of the brackets. That is a
			// relocation for `comment_position` to claim, and claiming it here would be
			// doubly wrong: this pattern declares `may_alter_char_frequency`, so a
			// mis-claim can vouch a SAFETY differential, yet a relocation moves no chars
			// at all and the "ours has MORE semantic chars" justification does not hold.
			const removed_text = hunk.removed_lines.join('\n');
			if (has_comment(removed_text)) return false;
			const added_text = added.join('\n');
			if (!has_comment(added_text)) return false;
			const added_code = strip_code(added_text);
			if (added_code === '') return false;
			return added_code === strip_code(removed_text);
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'comment_preserved',
				confidence: 'likely',
				hunk_indices,
				reason: 'We preserve a comment inside {…}/a tag that Prettier drops'
			};
		}
		return null;
	}
};

const short_expr_100: DivergencePattern = {
	id: 'short_expr_100',
	description: 'Short expression in block exceeds 100 chars, we break',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Blocks'],
	fixtures: [
		'svelte/blocks/each/long_prettier_divergence',
		'svelte/blocks/await/long_prettier_divergence',
		'svelte/blocks/key/long_prettier_divergence',
		'svelte/blocks/if/long_prettier_divergence',
		'svelte/blocks/if/inline_element_long_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		const block_expr_pattern = /\{#(?:if|each|await|key)/;

		// Check each hunk for block expressions in prettier's 101-110 band. The ours-side
		// evidence guard is the shared `long_line_rewrapped` shape — a wide prettier block
		// line is not enough; ours must have re-broken it AND spent every break it had.
		// This detector hand-rolled the count half alone, so a bug that left its own
		// over-width line in the same band was claimed purely from prettier's width.
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) =>
			long_line_rewrapped(hunk, ctx, {
				max_width: PRINT_WIDTH + 10,
				line_predicate: (l) => block_expr_pattern.test(l)
			})
		);

		if (hunk_indices.length > 0) {
			return {
				pattern: 'short_expr_100',
				confidence: 'likely',
				hunk_indices,
				reason: 'Short expression in block condition exceeds 100 chars, we break'
			};
		}
		return null;
	}
};

/** A head line of a block tag that takes an expression. */
const BLOCK_EXPRESSION_HEAD = /\{(?:#(?:if|each|await|key)|:else if)\s/;
/** An array or object literal written whole on a line of its own, as an array's element. */
const INLINE_LITERAL_ELEMENT = /^(?:\[.*\]|\{.*\})$/;

/**
 * The offsets in `text` that sit outside strings, with the bracket depth each stands at: a
 * closing bracket reads the depth it returns to.
 */
function* bracket_depths(text: string): Generator<{ index: number; depth: number }> {
	let depth = 0;
	let quote: string | null = null;
	for (let index = 0; index < text.length; index++) {
		const char = text[index];
		if (quote !== null) {
			if (char === '\\') index++;
			else if (char === quote) quote = null;
			continue;
		}
		if (char === "'" || char === '"' || char === '`') {
			quote = char;
			continue;
		}
		if (char === ')' || char === ']' || char === '}') depth--;
		yield { index, depth };
		if (char === '(' || char === '[' || char === '{') depth++;
	}
}

/** Whether an inline array or object literal holds two or more entries. */
const literal_has_entries = (literal: string): boolean =>
	[...bracket_depths(literal)].some(({ index, depth }) => depth === 1 && literal[index] === ',');

/** Whether `line` ends inside a block head it opens, one that takes an expression. */
const ends_inside_block_head = (line: string): boolean => {
	const start = line.search(BLOCK_EXPRESSION_HEAD);
	if (start === -1) return false;
	const head = line.slice(start);
	return [...bracket_depths(head)].every(({ index, depth }) => index === 0 || depth > 0);
};

/**
 * Reads the array whose `[` ends the line before `lines[start]`, broken one element per line at
 * `indent`, back to the text it has on one line. `null` when it is laid out any other way, or
 * breaks for no reason: an array breaks for two or more elements of one kind with two or more
 * entries each, or around an element that breaks.
 */
const flatten_broken_array = (
	lines: ReadonlyArray<string>,
	start: number,
	indent: string
): { flat: string; closer: number } | null => {
	const elements: Array<string> = [];
	let holds_broken = false;
	let i = start;
	while (true) {
		const line = lines[i];
		if (line === undefined) return null;
		if (line.startsWith(`${indent}]`)) break;
		if (elements.length > 0) {
			if (!elements[elements.length - 1].endsWith(',')) return null;
		}
		if (!line.startsWith(`${indent}\t`)) return null;
		const content = line.slice(indent.length + 1);
		if (content === '[') {
			const inner = flatten_broken_array(lines, i + 1, `${indent}\t`);
			if (inner === null) return null;
			const tail = lines[inner.closer].slice(indent.length + 2);
			if (tail !== '' && tail !== ',') return null;
			elements.push(`[${inner.flat}]${tail}`);
			holds_broken = true;
			i = inner.closer + 1;
		} else {
			if (!INLINE_LITERAL_ELEMENT.test(content.replace(/,$/, ''))) return null;
			elements.push(content);
			i++;
		}
	}
	if (elements.length === 0 || elements[elements.length - 1].endsWith(',')) return null;
	const is_matrix =
		elements.length > 1 &&
		elements.every((e) => e[0] === elements[0][0] && literal_has_entries(e.replace(/,$/, '')));
	return holds_broken || is_matrix ? { flat: elements.join(' '), closer: i } : null;
};

/** The one line `lines` stand for when every break in them is a {@link flatten_broken_array}'s. */
const flatten_broken_arrays = (lines: ReadonlyArray<string>): string | null => {
	const indent = /^\t*/.exec(lines[0])![0];
	let flat = lines[0];
	let i = 0;
	while (i < lines.length - 1) {
		if (!flat.endsWith('[')) return null;
		const array = flatten_broken_array(lines, i + 1, indent);
		if (array === null) return null;
		flat += array.flat + lines[array.closer].slice(indent.length);
		i = array.closer;
	}
	return flat;
};

/**
 * An array of two or more arrays or objects in a block head, which tsv breaks one element per
 * line at any width, as both formatters do outside a block head, and prettier keeps flat.
 *
 * Claimed only where ours, with each such array put back on one line, is prettier's line to the
 * byte: whitespace changed anywhere else, a clause or closer moved off the array's last line, an
 * element off its indent, or an array broken that stays flat is not this divergence.
 */
const block_head_nested_array: DivergencePattern = {
	id: 'block_head_nested_array',
	description: 'Array of arrays or objects in a block head breaks one element per line',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Blocks'],
	fixtures: ['svelte/blocks/head_nested_array_break_prettier_divergence'],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		const hunk_indices = find_matching_hunks(ctx.hunks, ({ removed_lines, added_lines }) => {
			if (removed_lines.length !== 1 || added_lines.length < 2) return false;
			return (
				ends_inside_block_head(added_lines[0]) &&
				flatten_broken_arrays(added_lines) === removed_lines[0]
			);
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'block_head_nested_array',
				confidence: 'likely',
				hunk_indices,
				reason: 'Array of arrays or objects in a block head breaks one element per line'
			};
		}
		return null;
	}
};

/**
 * Which §Uniform Forced-Continuation Indent site a re-indent sits under, or null.
 *
 * The rule is one rule — a **line** comment runs to end-of-line, so whatever the
 * author wrote after it cannot stay on that line; tsv keeps the comment where it
 * was written and drops the following token to a continuation line indented one
 * level, where prettier keeps it flush. The clauses below are the sites the doc
 * enumerates, each keyed on the line PRECEDING the hunk — the construct head the
 * comment split.
 *
 * Keying on that preceding line is what makes the detector safe to widen: an
 * ordinary indentation bug (a wrong conditional-type body indent, say) has no
 * comment above it and is never claimed, so this cannot mask the tsv defect class
 * it most resembles.
 *
 * @param prev_ours - Our line immediately above the hunk (the split construct head)
 * @param first_added - The hunk's first re-indented line, on our side
 */
function forced_continuation_site(
	prev_ours: string,
	first_added: string,
	language: string
): string | null {
	// `: Type` annotations — a `:` after an annotation target (identifier / `)` /
	// `]` / `}` / `>`) carrying a trailing line comment, via the shared
	// `build_type_annotation_doc`. A line-leading `:` (a ternary branch) is excluded
	// by requiring the preceding word/closer. Block comments may sit in the gap
	// between the two (`[k: T] /* x */ : // c`) — a `/* */` does not run to
	// end-of-line, so it never forces the break and only ever separates the target
	// from its colon.
	if (/[\w)\]}>][ \t]*(?:\/\*[^*]*\*\/[ \t]*)*:[ \t]*\/\//.test(prev_ours)) {
		return 'colon→type annotation';
	}

	// Declaration and module headers — an `import`/`export` header gap whose
	// comment forces the tail (source, declarator, binding) onto its own line.
	if (/^[ \t]*(?:import|export)\b.*\/\//.test(prev_ours)) return 'module header';

	// The DECLARATION half of the same doc bullet ("keyword→name"): a line comment
	// in a declaration's keyword-to-name gap (`function // c⏎f()`, `class // c⏎C {}`,
	// `enum // c⏎E {}`), which drops the name to a continuation indented one level
	// where prettier keeps it flat. The keyword must IMMEDIATELY precede the comment,
	// so a body-open-brace comment (`function f() { // c`) — an entirely different
	// gap — cannot match.
	//
	// The keyword set is closed to the three that are RESERVED words, because those
	// are the only ones with a witness. `interface`/`namespace`/`module`/`type` are
	// contextual keywords: with the name on the next line the construct is not a
	// declaration at all — Svelte's parser and prettier both REJECT the first three,
	// and all four tools agree to read `type` as an expression statement (`type;`),
	// so none of them can produce this divergence.
	if (/\b(?:function|class|enum)\b\*?[ \t]*\/\//.test(prev_ours)) return 'declaration header';

	// Prefix type operators — the `keyof` / `typeof` / `infer` operand hang, shared
	// via `append_keyword_value_line_comments`. The keyword must immediately precede
	// the comment, so a `typeof` elsewhere on a longer line does not qualify.
	if (/\b(?:keyof|typeof|infer)[ \t]*\/\//.test(prev_ours)) return 'prefix type operator';

	// Before-`:` key/binding gap — the complement of the annotation case: the
	// comment sits after the key (or its `?`/`!` marker) and the whole `: type`
	// continuation drops a level, via `build_marker_colon_line_continuation`. The
	// continuation LEADING with `:` is the discriminator; without it a bare trailing
	// comment above an indented line would match almost anything.
	if (/\/\//.test(prev_ours) && /^[ \t]*:/.test(first_added)) return 'key→colon gap';

	// Svelte braced heads — the head→value gap of every `{…}`, via the shared
	// `leading_line_comment_hangs_value`. Three spellings, each of which the TS
	// printer cannot produce, which is what keeps this clause from claiming an
	// ordinary object/block indent bug (the defect class it most resembles):
	//
	//  - a prefixed tag or block head (`{@html // c`, `{...// c`, `{#if // c`) —
	//    unambiguous markup;
	//  - an attribute or directive value (`data-attr={ // c`, `on:click={ // c`) — the
	//    space-less `={` is markup only, since a TS assignment prints ` = {`;
	//  - the bare `{expr}` tag as the whole line (`{ // c`), which is markup only in a
	//    SVELTE file: a line-leading `{` in TypeScript is a block statement, and one
	//    carrying a trailing `//` prints the same way, so this clause is language-gated
	//    rather than resting on the brace alone. (A `//` welded to the brace is no
	//    discriminator: tsv separates the two at an unprefixed braced head.)
	if (
		/\{(?:@(?:html|render|debug|attach)\b|\.\.\.|#\w+\b|:else if\b)[ \t]*\/\//.test(prev_ours) ||
		/=\{[ \t]*\/\//.test(prev_ours) ||
		(language === 'svelte' && /^[ \t]*\{[ \t]*\/\//.test(prev_ours))
	) {
		return 'Svelte braced head';
	}

	// Callee→`(` gap — a `//` between a callee and its argument list trails the callee
	// and the whole list drops a level, at every keyword that opens one (a plain callee,
	// `new`, a member callee, `import`) and at BOTH argument spellings: the empty list
	// reaches it through `build_empty_args_parens_doc`, and a non-empty one because the
	// gap splits at the `(`. The continuation LEADING with `(` is the discriminator — the
	// same shape the key→`:` clause uses, and for the same reason: a bare trailing comment
	// above an indented line would otherwise match almost anything.
	if (/\/\//.test(prev_ours) && /^[ \t]*\(/.test(first_added)) return 'callee→`(` gap';

	// No clause for an OWN-LINE comment leading the continuation: where the author
	// wrote the comment on its own line, prettier relocates the comment itself, so
	// the hunk carries that relocation and is not a pure re-indent at all —
	// `comment_position` claims it. A clause here would have no witness.
	return null;
}

const forced_continuation_indent: DivergencePattern = {
	id: 'forced_continuation_indent',
	description:
		'tsv indents a comment-forced continuation one level (annotation, declaration/module header, prefix type operator, key→`:` gap, callee→`(` gap, Svelte braced head); prettier keeps it flush',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['Uniform Forced-Continuation Indent', 'Comment Position Philosophy'],
	fixtures: [
		'typescript/types/comments/annotation_continuation_indent_prettier_divergence',
		'typescript/expressions/calls/callee_line_comment_args_prettier_divergence',
		'typescript/modules/imports/source_line_comment_prettier_divergence',
		'typescript/modules/exports/source_line_comment_prettier_divergence',
		'typescript/modules/exports/empty_no_from_line_comment_prettier_divergence',
		'typescript/types/infer/keyword_line_comment_prettier_divergence',
		'typescript/types/type_operator_keyword_line_comment_prettier_divergence',
		'typescript/types/type_members/index_signature_key_colon_line_comment_prettier_divergence',
		'typescript/types/type_members/index_signature_bracket_colon_value_line_comment_prettier_divergence',
		'typescript/declarations/class/index_signature_bracket_line_comment_positions_prettier_divergence',
		// The declaration-header clause's only witness, so it is listed deliberately:
		// if this fixture stops being claimed the clause is dead, and nothing else
		// would say so.
		'typescript/syntax/comments/keyword_name_line_comment_prettier_divergence',
		// The Svelte-braced-head clause's witnesses, one per spelling: the family
		// sweep covers the prefixed tags and the `={` attribute values, the `on:`
		// sample covers a directive value whose expression self-expands, and the
		// expression-tag pair covers the bare `{//` line.
		'svelte/syntax/comments/expr_leading_line_prettier_divergence',
		'svelte/directives/on/line_comment_prettier_divergence',
		'svelte/syntax/comments/expression_tag_line_comment_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'typescript' && ctx.language !== 'svelte') return null;
		const ours_lines = ctx.ours_lines!;

		// Which sites fired, for the reason line — a file's continuations can come from
		// more than one gap, and naming them is what makes `--explain` actionable.
		const sites = new Set<string>();
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			// Indentation-only by construction, so claiming the hunk can never mask a
			// content change — the whole basis for this detector being safe to widen. A
			// Svelte braced head also drops its CLOSER to its own line when the content
			// indents, which is one extra added line and still whitespace-only, so the
			// shape tests run over the folded pair ([`fold_dropped_closer`]).
			const folded = is_pure_reindent(hunk) ? hunk : fold_dropped_closer(hunk);
			if (folded === null) return false;
			// Normally the head sits above the hunk; it sits INSIDE it when the head line
			// itself changed ([`split_leading_head`], the unprefixed `{ // c` separator).
			// Both arms end in the same pair — a head line and the continuation under it —
			// but only the first needs a line above the hunk at all, so the
			// nothing-above-us guard belongs on that arm rather than ahead of the choice
			// (an unprefixed tag at line 0 is exactly the case it would reject there).
			const split = is_pure_reindent(folded) ? null : split_leading_head(folded);
			const lines = split?.rest ?? folded;
			let head: string;
			if (split !== null) {
				head = split.head;
			} else {
				const start = hunk.ours_range?.start;
				if (start == null || start === 0) return false;
				head = ours_lines[start - 1] ?? '';
			}
			if (!is_pure_reindent(lines)) return false;
			// "one level" below the head, as the rule states it: any other depth is a
			// different layout difference and stays unclaimed.
			if (!indents_one_level_below(lines, head)) return false;
			const site = forced_continuation_site(head, lines.added_lines[0], ctx.language);
			if (site === null) return false;
			sites.add(site);
			return true;
		});

		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'forced_continuation_indent',
			confidence: 'likely',
			hunk_indices,
			reason: `comment-forced continuation indents one level where prettier keeps it flush (${[...sites].join(', ')})`
		};
	}
};

const inline_sibling_newline_flow: DivergencePattern = {
	id: 'inline_sibling_newline_flow',
	description:
		'tsv flows an inline sibling isolated by authored newlines back onto the content line (Svelte 5 collapses the inter-sibling run to one space, so the SPELLING of the separator carries no signal); prettier keeps the authored newline',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Inline content block-style'],
	fixtures: [
		'svelte/elements/inline_sibling_newline_flow_prettier_divergence',
		'svelte/expressions/angle_escaped_prettier_divergence'
	],
	// NOT a char-frequency alterer: the rule respells a separator (newline -> space) and
	// never adds or drops a semantic character. Left at the default `false` so it can
	// explain a hunk for bucketing but can never vouch for a SAFETY differential.
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		const ours_regions = ctx.ours_code_regions ?? [];
		const prettier_regions = ctx.prettier_code_regions ?? [];

		// A blank line is an authored separator the flow rule never crosses — it is one of
		// the rule's documented exclusions — so a hunk carrying one on either side is not
		// this pattern's business. Declining outright is also what keeps the weld below
		// honest: dropping blanks before welding would let an EATEN blank line satisfy the
		// equality (`A⏎⏎B` and `A B` both weld to `A B`), absorbing a real authoring-intent
		// change into a layout claim.
		const has_blank_line = (lines: string[]): boolean => lines.some((l) => l.trim().length === 0);

		// The normalized form both checks below read. Safe to compare directly once the
		// blank-line guard above has run: every line carries content.
		const trimmed_lines = (lines: string[]): string[] => lines.map((l) => l.trim());

		// FAMILY SIGNATURE: at least one welded seam must sit at a sibling boundary — the
		// left line ends a tag/expression (`>` or `}`) or the right line opens one (`<` or
		// `{`). A pure prose rewrap has neither and belongs to the fill patterns.
		const opens_tag = /^[<{]/;
		const has_sibling_seam = (trimmed: string[]): boolean =>
			trimmed.some(
				(left, i) =>
					i + 1 < trimmed.length &&
					(left.endsWith('>') || left.endsWith('}') || opens_tag.test(trimmed[i + 1]))
			);

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			// A hunk inside <script>/<style> is program/string bytes, never a template
			// separator — refuse it outright. Checked per side against that side's own
			// line ranges, since the diff shifts them independently.
			if (
				overlaps_code_region(hunk.ours_range, ours_regions) ||
				overlaps_code_region(hunk.prettier_range, prettier_regions)
			) {
				return false;
			}
			if (hunk.added_lines.length === 0 || hunk.removed_lines.length === 0) return false;
			// DIRECTIONAL: flowing collapses lines — or, when the flowed run is over-width,
			// re-breaks at a LATER boundary (the equal-count arm below). This pattern never
			// claims a hunk where ours is the side that BROKE more.
			if (hunk.added_lines.length > hunk.removed_lines.length) return false;
			if (has_blank_line(hunk.removed_lines) || has_blank_line(hunk.added_lines)) return false;

			const prettier_trimmed = trimmed_lines(hunk.removed_lines);
			if (!has_sibling_seam(prettier_trimmed)) return false;

			const ours_trimmed = trimmed_lines(hunk.added_lines);
			const prettier_weld = prettier_trimmed.join(' ');
			const ours_weld = ours_trimmed.join(' ');

			// RE-PACK COMPOSITION (equal line counts): the flow rule respells the authored
			// newline as the space it renders as, and the fill then re-breaks the
			// over-width run at a later boundary — the line count doesn't drop, the break
			// MOVES. Claimable only in the pack direction, keyed on content: ours' first
			// line strictly EXTENDS prettier's (the break moved later), every ours line
			// holds the hard print-width limit, and the strict weld equality below proves
			// preservation. The mirror shape — ours breaking EARLIER than prettier though
			// the packed form fits — is a formatter defect (the deep inline-container
			// early break pins it) and fails the extension key, staying unclaimed.
			if (hunk.added_lines.length === hunk.removed_lines.length) {
				return (
					ours_trimmed[0].startsWith(prettier_trimmed[0] + ' ') &&
					ours_holds_print_width(hunk) &&
					prettier_weld === ours_weld
				);
			}

			// CONTENT-PRESERVATION PROOF: welding each side's trimmed lines with a single
			// space yields the same string. The rule's whole effect is respelling a line
			// boundary as the space it already renders as, so both spellings weld to one
			// form; anything else fails. A dropped or added character fails it, and so does
			// a change in intra-line spacing (the weld normalizes only at line boundaries,
			// never inside a line) — which is what keeps this strictly narrower than a
			// `strip_all_ws` equality. Crucially it also fails on the GLUE direction
			// (prettier `A⏎B` vs ours `AB`, no separator at all): that welds to `A B`
			// against `AB`, so a formatter that ate an inter-sibling space is never
			// absorbed here.
			if (prettier_weld === ours_weld) return true;

			// COMPOSED WITH THE FRAGMENT-EDGE TRIM. One hunk can carry this respelling AND
			// the Svelte-mirror boundary trim at once (`<a> x </a>⏎and y` → `<a>x</a> and
			// y`): the weld above fails on the trimmed run, and the trim rule's own
			// equality fails on the collapsed line, so the hunk falls through BOTH and the
			// file surfaces as `unknown` though every byte of it is sanctioned. Re-run the
			// weld through the trim's own normalizer (`collapse_fragment_edge_ws`, shared
			// with `svelte_boundary_ws_trim` below) so the composition is claimable without
			// either rule widening the class it claims alone.
			//
			// Still a proof, not an escape hatch: the normalizer erases only FRAGMENT-EDGE
			// runs — the exact class the compiler deletes — so an eaten INTER-SIBLING space
			// survives on both sides and still fails the equality, and the `count_ws` guard
			// mirrors the trim's direction (it only ever removes), so ours ADDING boundary
			// whitespace is never claimed here.
			return (
				count_ws(ours_weld) < count_ws(prettier_weld) &&
				collapse_fragment_edge_ws(prettier_weld) === collapse_fragment_edge_ws(ours_weld)
			);
		});

		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'inline_sibling_newline_flow',
			confidence: 'likely',
			hunk_indices,
			reason:
				'inline sibling flowed back onto the content line (the authored newline respelled as the space it renders as); prettier keeps the newline'
		};
	}
};

const inline_content_block_style: DivergencePattern = {
	id: 'inline_content_block_style',
	description:
		"whitespace-only reflows where tsv's block-style layout reaches past prettier's: a control-flow body or a declaration on a line of its own, a whitespace-collapsing container (table/select/…) one child per line, an inline element started on a fresh line, a comment-first content run on its own line, a closing `>` dangled before a glued follower; prettier hugs the body to its head or the comment to the tag, keeps the container inline, opens the element at the end of the text line, or keeps the boundary in place",
	languages: ['svelte'],
	conformance_sections: ['Svelte: Inline content block-style', 'Svelte: Blocks'],
	fixtures: [
		'svelte/tags/declaration_own_line_prettier_divergence',
		'svelte/blocks/snippet/own_line_prettier_divergence',
		'svelte/blocks/snippet/inline_element_long_prettier_divergence',
		'svelte/elements/inline_sibling_gt_dangle_prettier_divergence',
		'svelte/elements/block_body_drop_nested_siblings_prettier_divergence',
		'svelte/elements/block_multiline_attrs_content_hug_prettier_divergence',
		'svelte/elements/inline_if_sibling_fill_long_prettier_divergence',
		'svelte/elements/inline_break_before_wrap_long_prettier_divergence',
		'svelte/elements/inline_break_before_component_long_prettier_divergence',
		'svelte/elements/inline_break_before_void_long_prettier_divergence',
		'svelte/elements/ws_collapsing_containers_prettier_divergence',
		'svelte/elements/implicit_close_table_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		// SAFETY GATE — a claim is admissible only where the ours/prettier text carries the
		// same non-whitespace characters in the same order, so "pure-layout reflow" is
		// proven rather than plausible and a real content change (a dropped comment, a
		// normalized quote) can never be absorbed. Held at two scopes, because the scope
		// decides how far one relocation may be claimed to reach:
		//   - WHOLE FILE — nothing is hidden in ANY hunk, so the reflow may claim the whole
		//     diff (see the claim below: its relocated content and dangled delimiters land
		//     in separate, sometimes non-adjacent hunks).
		//   - otherwise — some OTHER pattern's char-changing divergence coexists in the file
		//     (`self_closing_nonvoid`'s `<i />` → `<i></i>` beside this reflow, the
		//     `prettier/tests/format/html/tags/tags.html` shape). Disabling the detector
		//     wholesale there left this pattern's own hunks unexplained and collapsed
		//     `safety_vouched` on a file where every hunk was separately sanctioned — a
		//     gated SAFETY violation with no formatter change. So fall back to the same
		//     proof applied PER HUNK: strictly local, and for the hunk it claims strictly
		//     stronger than the whole-file form.
		const file_ws_only = strip_all_ws(ctx.ours) === strip_all_ws(ctx.prettier);
		const hunk_ws_only = (hunk: DiffHunk): boolean =>
			strip_all_ws(hunk.removed_lines.join('\n')) === strip_all_ws(hunk.added_lines.join('\n'));

		// FAMILY SIGNATURE — confirm the reflow is the block-style design choice, not
		// some other whitespace-only difference. Two markers on a CHANGED line, both
		// produced only by tsv keeping a construct intact and dropping its content to
		// its own line:
		//   - a *dangled* tag delimiter: a closing tag whose `>` moved off (`…</tag` at
		//     EOL, no `>`) or a `>` that moved to the start of a line (`>` alone, or
		//     prefixing the hugged content / next tag); or
		//   - a *dropped block body*: a control-flow head (`{#if …}` / `{#each …}` /
		//     `{#await …}` / `{#key …}` / `{#snippet …}`) sitting ALONE on one of OUR
		//     lines, where prettier hugged the body onto the head line (the §Svelte:
		//     Blocks uniform body-drop). Ours-side only, and "alone" — inside `<pre>`
		//     the body stays hugged so ours never isolates the head, so this does not
		//     reach the `<pre>` print-width case.
		// Other whitespace-only divergences carry NEITHER marker — verbatim
		// `format-ignore`, empty-destructure `{}` vs `{ }`, a moved attribute-list
		// comment, a `<pre>` print-width attr wrap — and stay unclaimed for their own
		// detector (broader open-tag / element-alone markers were tried and rejected:
		// they false-match exactly those forms). One body-drop variant stays uncovered:
		// where prettier instead wraps an element's *attributes* (no `>` dangle and the
		// head was never hugged), which has no safe marker distinct from those forms.
		// The tag-name class admits `:` and `.` — a dangled `</svelte:element` or `</Foo.Bar` is
		// the same marker as `</div`, and a Svelte closing tag can carry either.
		const dangle_close = /<\/[A-Za-z][\w.:-]*[ \t]*$/; //               `</tag` at EOL
		const dangle_open = /^[ \t]*>/; //                                  `>` starts a line
		const block_head_alone = /^[ \t]*\{#(?:if|each|await|key|snippet)\b[^}]*\}[ \t]*$/;
		// The block body boundary is render-free, so tsv breaks it whenever the body renders
		// multiline while prettier welds the body to the tag. Two more ours-side markers for
		// that break, neither of which the `alone` head marker sees:
		//   - the head ENDS an our-line that has a prefix (a preceding sibling the block hugs
		//     — `{fn(x)}{#if …}` — where prettier hugged the body onto that same line); and
		//   - a branch / close tag (`{:else}`, `{:else if …}`, `{:then …}`, `{:catch …}`,
		//     `{/if}`, …) sits ALONE on an our-line, where prettier welded it to the body.
		// Both are produced only by tsv breaking a boundary prettier keeps hugged. The other
		// whitespace-only svelte divergences carry neither (verbatim `prettier-ignore` /
		// region-markers, `<svelte:element>` attr wrap, an html template literal) — they have
		// no block tag on a changed line at all.
		const block_head_at_eol = /\{#(?:if|each|await|key|snippet)\b[^}]*\}[ \t]*$/;
		const block_branch_alone =
			/^[ \t]*\{[:/](?:else|then|catch|if|each|await|key|snippet)\b[^}]*\}[ \t]*$/;
		// A DECLARATION on its own our-line (§"A DECLARATION TAKES ITS OWN LINE"): a
		// `{@const}` / `{const …}` / `{let …}` tag, or a one-lined `{#snippet …}…{/snippet}`,
		// alone on an added line — produced only by tsv giving the declaration its own line
		// where prettier welded it to the content beside it (`docs{#snippet icon()}…`). The
		// multi-line snippet form is already covered by `block_head_alone` above; this is the
		// short body that stays on the head's line. Ours-side only.
		const declaration_alone =
			/^[ \t]*(?:\{@const\b.*\}|\{(?:const|let)\b.*\}|\{#snippet\b.*\{\/snippet\})[ \t]*$/;
		// The whitespace-collapsing-container block-style (§"reaches inter-sibling whitespace …
		// a whitespace-collapsing container"): inside `<table>`/`<tbody>`/`<thead>`/`<tfoot>`/
		// `<tr>`/`<colgroup>`/`<select>`/`<datalist>` the compiler removes inter-sibling
		// whitespace entirely, so tsv lays the container out block-style — each child on its own
		// line — where prettier keeps it inline on one line. The marker is one of those container
		// open/close tags sitting ALONE on an OUR line: prettier keeps content after the open tag
		// (`<select><option>…`), so the tag is never alone on its side. Content-keyed on the exact
		// `can_remove_entirely` name set — an ordinary parent's inter-sibling space is
		// render-significant and never block-styled this way, so it carries no such marker. This
		// is a subset of the whole-diff the whole-file `strip_all_ws` SAFETY gate above already
		// proved whitespace-only.
		const container_tag_alone =
			/^[ \t]*<\/?(?:table|tbody|thead|tfoot|tr|colgroup|select|datalist)\b[^<>]*>[ \t]*$/;
		// The comment-first arm: an inline element whose content OPENS with an HTML comment
		// (`<span><!--⏎-->…`). Block-style gives the content its own line, comment included —
		// the comment's `<!--` opens OUR line where prettier welds it to the open tag, and the
		// closing `-->` stands alone on our line where prettier welds it to the close tag.
		// Both markers are one-sided by construction: prettier never starts a line with the
		// delimiter it just welded, and a comment that opens its own line in BOTH outputs is
		// not on a changed line at all. Read as a PAIR across the hunk's two sides so a
		// same-shaped whitespace-only hunk with no weld on prettier's side stays unclaimed.
		const comment_open_alone = /^[ \t]*<!--/; //                         ours: `<!--` opens the line
		const welded_open_comment = /<[A-Za-z][\w.:-]*(?:[ \t][^<>]*)?><!--/; // prettier: `<tag><!--`
		const comment_close_alone = /^[ \t]*-->[ \t]*$/; //                  ours: `-->` alone
		const welded_close_comment = /-->[ \t]*<\/[A-Za-z][\w.:-]*>/; //     prettier: `--></tag>`
		const comment_first_signature = (hunk: DiffHunk): boolean =>
			(hunk.added_lines.some((l) => comment_open_alone.test(l)) &&
				hunk.removed_lines.some((l) => welded_open_comment.test(l))) ||
			(hunk.added_lines.some((l) => comment_close_alone.test(l)) &&
				hunk.removed_lines.some((l) => welded_close_comment.test(l)));
		// The break-before posture (§"The rule reaches the element's own *position*"): an
		// inline element preceded by same-line text that must wrap starts a FRESH line in
		// ours, where prettier dangles the OPENING tag on the overflowing text line. The
		// mirror of `dangle_close`, on the PRETTIER (removed) side — a `<tag` that begins
		// after same-line text + a space (the "dangle after a space" the rule forbids),
		// at EOL. Two prettier forms, both absent from ours (which broke before the tag):
		//   (a) the COMPLETE open tag trails the text and only the content/close dangle
		//       (`…using <MdnLink path="…">` at EOL — the collapse/block-style sub-shape); or
		//   (b) the open tag's ATTRIBUTES wrap, so the bare tag NAME trails the text
		//       (`…with the <TomeLink` at EOL) and `>`/`/>` lands on its own line.
		// The leading `\S[ \t]` (text + one space before `<`) is what keeps this off the
		// rejected broad "open-tag at line start" markers: an element that legitimately
		// begins its own line is indent-only before `<` and never matches. The element may
		// carry a glued word PREFIX (`= var(<StyleVariableButton …>` — the word and its
		// element are one welded unit, §Svelte: Inline content block-style; the unit
		// travels whole in ours, and prettier opens it mid-line), so `[^<>{}\s]*` admits
		// word bytes between the boundary space and the `<` — never tag/brace/space
		// structure, so the anchoring space stays the unit's own leading boundary. This is
		// the same weld `spaced_tag_travel`'s prefix scan-back walks for `{expr}` tags
		// (its stop set `[ \t<>{}]` is this class's complement) — keep the two in step.
		// `[A-Za-z]` after `<` excludes a closing `</tag`; the tag-name class admits
		// `:`/`.` /`-` (`<svelte:element`, `<Foo.Bar`, custom elements) like the dangle
		// markers above.
		const dangle_open_tag_after_text = /\S[ \t][^<>{}\s]*<[A-Za-z][\w.:-]*(?:[ \t][^<>]*>)?[ \t]*$/;
		const has_signature = (hunk: DiffHunk): boolean =>
			hunk.removed_lines
				.concat(hunk.added_lines)
				.some((l) => dangle_close.test(l) || dangle_open.test(l)) ||
			hunk.removed_lines.some((l) => dangle_open_tag_after_text.test(l)) ||
			comment_first_signature(hunk) ||
			hunk.added_lines.some(
				(l) =>
					block_head_alone.test(l) ||
					block_head_at_eol.test(l) ||
					block_branch_alone.test(l) ||
					container_tag_alone.test(l) ||
					declaration_alone.test(l)
			);
		const signature_hunks = ctx.hunks.filter(has_signature);
		if (signature_hunks.length === 0) return null;

		// The reflow is one content-preserving block-style relocation spanning the
		// whole diff (the relocated content and the dangled delimiters land in
		// separate, sometimes non-adjacent hunks), so claim every hunk. Only the
		// whole-file proof establishes that span, though — under the per-hunk fallback
		// a hunk is claimable only on its own evidence: it must carry the signature AND
		// prove preservation on its own lines. An unrelated whitespace divergence
		// (verbatim `format-ignore`, `{}` vs `{ }`) therefore still stays unclaimed for
		// its own detector rather than being absorbed here.
		const hunk_indices = file_ws_only
			? ctx.hunks.map((h) => h.index)
			: signature_hunks.filter(hunk_ws_only).map((h) => h.index);
		if (hunk_indices.length === 0) return null;

		return {
			pattern: 'inline_content_block_style',
			confidence: 'likely',
			hunk_indices,
			reason:
				"block-style reach beyond prettier's (a body, declaration or container child on its own line, an element started on a fresh line, a delimiter dangled on one side only); whitespace-only"
		};
	}
};

/**
 * Index of the first `{` on `line` that no later `}` on the same line closes, or -1.
 *
 * Unmatched CLOSERS at the head (a continuation line inside a broken expression, `: ''}`)
 * are ignored — only an open the line itself leaves dangling counts as a mid-line-opened
 * or line-start-opened tag.
 */
const unmatched_open_brace = (line: string): number => {
	const open_stack: number[] = [];
	for (let i = 0; i < line.length; i++) {
		const c = line[i];
		if (c === '{') open_stack.push(i);
		else if (c === '}' && open_stack.length > 0) open_stack.pop();
	}
	return open_stack.length > 0 ? open_stack[0] : -1;
};

/**
 * Weld one diff side's lines into the flat spelling of its content. The join is
 * expression-aware: a break after `(`/`[` or before `)`/`]` welds to nothing (the flat form
 * of a broken call — `f(⏎'x'⏎)` is `f('x')`), every other line boundary to the one space it
 * stands for. Strictly narrower than a strip-all-ws equality: intra-line spacing is
 * preserved verbatim, so a dropped or added character — or an eaten space inside a line —
 * still fails the comparison.
 */
const weld_expression_lines = (lines: string[]): string => {
	let out = '';
	for (const l of lines) {
		const t = l.trim();
		if (out.length === 0) {
			out = t;
			continue;
		}
		const glue =
			out.endsWith('(') || out.endsWith('[') || t.startsWith(')') || t.startsWith(']') ? '' : ' ';
		out += glue + t;
	}
	return out;
};

/**
 * Whether the tag opening at `lines[at][brace]` is FORCED to break internally: its flat
 * spelling (continuation lines welded back through the balancing `}`) cannot fit within
 * print width even starting from the line's own indent — the best case any travel could
 * buy it. That is the only sanctioned reason for tsv to leave a tag's `{` open at end of
 * line (the travel rule's break-internally arm, and the hard-width second-tag context —
 * see `fill_expr_travel_middle_before_long_prettier_divergence`); a tag torn open despite
 * fitting flat is a formatter defect the caller must surface, never absorb. A tag that
 * never balances inside the bounded window answers false (under-claims).
 */
const tag_break_is_forced = (lines: string[], at: number, brace: number): boolean => {
	const first = lines[at];
	let flat = '';
	let depth = 0;
	const limit = Math.min(lines.length, at + 40);
	for (let k = at; k < limit; k++) {
		const seg = k === at ? first.slice(brace) : lines[k].trim();
		if (k > at) {
			flat +=
				flat.endsWith('(') || flat.endsWith('[') || seg.startsWith(')') || seg.startsWith(']')
					? ''
					: ' ';
		}
		for (const c of seg) {
			flat += c;
			if (c === '{') depth++;
			else if (c === '}') {
				depth--;
				if (depth === 0) {
					const indent = first.slice(0, first.length - first.trimStart().length);
					return visual_width(indent) + visual_width(flat) > PRINT_WIDTH;
				}
			}
		}
	}
	return false;
};

const spaced_tag_travel: DivergencePattern = {
	id: 'spaced_tag_travel',
	description:
		'tsv travels a spaced {expr} tag whose expression cannot fit flat to a fresh line (collapsing flat there when it fits, breaking internally when not); prettier stops measuring at the first internal break, keeps the tag on the text line and opens it mid-line',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Elements'],
	fixtures: [
		'svelte/elements/fill_spaced_tag_travel_long_prettier_divergence',
		'svelte/elements/fill_expr_travel_continuation_long_prettier_divergence',
		'svelte/elements/fill_expr_travel_middle_long_prettier_divergence',
		'svelte/elements/fill_expr_travel_middle_before_long_prettier_divergence'
	],
	// NOT a char-frequency alterer: the rule respells line boundaries (newline ↔ space, plus
	// the no-space joins at an expression's paren breaks) and never adds or drops a semantic
	// character. Left at the default `false` so it can explain a hunk for bucketing but can
	// never vouch for a SAFETY differential.
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;
		const ours_lines = ctx.ours_lines!;
		const ours_regions = ctx.ours_code_regions ?? [];
		const prettier_regions = ctx.prettier_code_regions ?? [];

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			// Template markup only — a brace inside <script>/<style> is program bytes.
			if (
				overlaps_code_region(hunk.ours_range, ours_regions) ||
				overlaps_code_region(hunk.prettier_range, prettier_regions)
			) {
				return false;
			}
			if (hunk.added_lines.length === 0 || hunk.removed_lines.length === 0) return false;
			// A blank line is an authored separator this rule never touches.
			if (
				hunk.added_lines.some((l) => l.trim().length === 0) ||
				hunk.removed_lines.some((l) => l.trim().length === 0)
			) {
				return false;
			}

			// FAMILY SIGNATURE, prettier side: a tag OPENED mid-line after text and a SPACE —
			// an unmatched `{` with content before it and whitespace in front of the welded
			// unit's HEAD. The tag may carry a glued word prefix (`opcodes ({expr…` — the
			// word `(` and its tag are the smallest welded unit, §Print Width Philosophy),
			// so the boundary asked about is the whitespace before the PREFIX, reached by
			// scanning back over word bytes — never across tag/brace/space structure. The
			// spacing is load-bearing twice over: a line-START unit (j === 0) is the
			// traveled form (ours' own shape, which prettier only ever keeps, never
			// produces), and a unit glued straight onto the previous WORD with no boundary
			// at all (`token{thread.token_count !==` — prettier's fill packing a welded
			// word+tag pair past the width) belongs to the glued-pair rule, not this one,
			// so neither may claim here. (That glued-pair shape has no whitespace between
			// the word and its OWN start — the scan-back reaches line start or indent —
			// which is exactly what the j-checks refuse.)
			const prettier_midline = hunk.removed_lines.some((l) => {
				const i = unmatched_open_brace(l);
				if (i <= 0) return false;
				let j = i;
				while (j > 0 && !/[ \t<>{}]/.test(l[j - 1])) j--;
				if (j === 0) return false;
				const before = l[j - 1];
				return (before === ' ' || before === '\t') && l.slice(0, j).trim().length > 0;
			});
			if (!prettier_midline) return false;

			// OURS side: the traveled layout never overruns print width…
			if (!ours_holds_print_width(hunk)) return false;

			// …and never tears open a tag that could have rendered flat. An unmatched `{` on
			// an our-line is legitimate only where the expression is FORCED to break — wider
			// than print width even from a fresh line (`tag_break_is_forced`). A tag torn open
			// despite fitting is a formatter defect (zzz's DiskfileMetrics/ThreadListitem pin
			// that shape) and must surface as partial/unknown, never be absorbed here.
			let ours_has_unmatched = false; // among ADDED lines — the traveled side's own layout
			if (hunk.ours_range) {
				const in_range = ours_lines_in_hunk(ours_lines, hunk);
				for (let k = 0; k < in_range.length; k++) {
					const i = unmatched_open_brace(in_range[k]);
					if (i < 0) continue;
					if (hunk.added_lines.includes(in_range[k])) ours_has_unmatched = true;
					if (!tag_break_is_forced(ours_lines, hunk.ours_range.start + k, i)) return false;
				}
			}

			// WIDTH MOTIVE: travel exists only past print width. When the traveled tag broke
			// internally, the forced check above already proved the overflow (the tag alone
			// exceeds print width from its indent). Otherwise — travel-and-collapse-flat —
			// the hunk's own flat spelling must overflow from the traveled side's indent
			// (every committed travel fixture crosses 100 by construction). A short
			// respelling is some other reflow and stays unclaimed.
			if (!ours_has_unmatched) {
				const first_added = hunk.added_lines[0];
				const added_indent = first_added.slice(
					0,
					first_added.length - first_added.trimStart().length
				);
				if (
					visual_width(added_indent) + visual_width(weld_expression_lines(hunk.added_lines)) <=
					PRINT_WIDTH
				) {
					return false;
				}
			}

			// CONTENT-PRESERVATION PROOF: both sides weld to one flat spelling.
			return weld_expression_lines(hunk.removed_lines) === weld_expression_lines(hunk.added_lines);
		});

		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'spaced_tag_travel',
			confidence: 'likely',
			hunk_indices,
			reason:
				'spaced wide expression tag traveled to a fresh line (collapsing flat or breaking internally there); prettier keeps it on the text line and opens it mid-line'
		};
	}
};

/**
 * An inline element's opening tag at the END of a prettier line: `<name …>` or a bare
 * `<name` whose attributes break onto the next lines. Captures the tag name.
 */
const trailing_open_tag = /<([A-Za-z][\w:.-]*)(?:\s[^<>]*)?>?$/;

/**
 * The welded unit's head on a prettier line that opens an element at its end: scan back from
 * the `<` over glued bytes (a word, a `{tag}`, a closed glued element) to the whitespace in
 * front of the unit. Null when the unit starts the line — there is no boundary in front of it
 * to spend, so nothing travels (the glued-before shapes, whose break lands elsewhere).
 */
function unit_head_before_open(line: string, open: number): string | null {
	let j = open;
	while (j > 0 && line[j - 1] !== ' ' && line[j - 1] !== '\t') {
		// A glued tag or `{expr}` is one byte run however it is spaced inside
		// (`<Comp1 />.w<Comp2`): step over it whole to the bracket that opens it.
		const close = line[j - 1];
		const opener = close === '>' ? '<' : close === '}' ? '{' : null;
		const at = opener === null ? -1 : line.lastIndexOf(opener, j - 2);
		j = at >= 0 ? at : j - 1;
	}
	if (j === 0 || line.slice(0, j).trim().length === 0) return null;
	return line.slice(j, open);
}

const inline_element_travel: DivergencePattern = {
	id: 'inline_element_travel',
	description:
		'tsv moves an element (with whatever is welded to its front) to a fresh line intact rather than leave its opening tag at the end of a text line — an inline element that no longer fits there, or a block element after spaced text, which takes its own line at any width (the predicate keys on no element class); prettier keeps the opening tag at the line end and opens the element there, its content on lines of its own',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Inline content block-style'],
	fixtures: [
		'svelte/elements/inline_element_wide_long_prettier_divergence',
		'svelte/elements/inline_welded_run_travel_long_prettier_divergence',
		'svelte/elements/inline_break_before_glued_long_prettier_divergence'
	],
	// NOT a char-frequency alterer: both sides carry the same non-whitespace bytes in the
	// same order (the content gate below), so it may explain a hunk but never vouches for a
	// SAFETY differential.
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;
		const ours_regions = ctx.ours_code_regions ?? [];
		const prettier_regions = ctx.prettier_code_regions ?? [];

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (
				overlaps_code_region(hunk.ours_range, ours_regions) ||
				overlaps_code_region(hunk.prettier_range, prettier_regions)
			) {
				return false;
			}
			if (hunk.added_lines.length === 0 || hunk.removed_lines.length === 0) return false;
			// A blank line is an authored separator this rule never touches.
			if (
				hunk.added_lines.some((l) => l.trim().length === 0) ||
				hunk.removed_lines.some((l) => l.trim().length === 0)
			) {
				return false;
			}
			// CONTENT GATE: a pure whitespace reflow — every boundary either side moves is a
			// render-free one (inter-node whitespace collapses to one space, a content edge is
			// trimmed), so a single non-whitespace difference is some other divergence.
			if (strip_all_ws(hunk.removed_lines.join('')) !== strip_all_ws(hunk.added_lines.join(''))) {
				return false;
			}
			// OURS: every line within print width, save a unit that overruns from line start.
			if (!ours_spent_every_break(hunk, overrun_regime(hunk, ctx))) return false;

			// PRETTIER: a line that ends by opening an element mid-line, after the whitespace in
			// front of the unit, whose closing tag later starts a line of its own — the element
			// opened at the end of the text line.
			return hunk.removed_lines.some((line, i) => {
				const m = trailing_open_tag.exec(line);
				if (!m) return false;
				const name = m[1];
				if (VOID_ELEMENT_NAME.test(name)) return false;
				const head = unit_head_before_open(line, m.index);
				if (head === null) return false;
				// A self-closing tag whose attributes broke closes on a `/>` line instead.
				const close = new RegExp(`^\\s*(?:</${escape_regex(name)}\\s*>|/>)`);
				if (!hunk.removed_lines.slice(i + 1).some((l) => close.test(l))) return false;
				// OURS: the same unit starts a line — it travelled, with its glued head.
				const unit = head + '<' + name;
				return hunk.added_lines.some((l) => l.trimStart().startsWith(unit));
			});
		});

		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'inline_element_travel',
			confidence: 'likely',
			hunk_indices,
			reason:
				'element moved intact to a fresh line; prettier keeps its opening tag at the end of the text line and opens the element there'
		};
	}
};

/**
 * The whitespace class `svelte_boundary_ws_trim`'s collapse-equality erases: FRAGMENT-EDGE
 * runs only, mirroring the compiler's `clean_nodes` (which deletes every fragment-edge run
 * at compile). Inter-sibling runs are deliberately NOT erased — Svelte collapses those to
 * one space, they never vanish, so a formatter deleting one changes the render and must
 * fail the equality rather than be claimed as the sanctioned trim.
 */
/**
 * Void elements have no content fragment, so a run after their tag is inter-sibling.
 *
 * The authority is the Rust list — `VOID_NAMES` in `crates/tsv_svelte/src/html/elements.rs`
 * (mirroring Svelte's `VOID_ELEMENT_NAMES`), which the formatter itself classifies
 * against; this is a hand-copy of it and must track it. `command` and `keygen` are
 * obsolete in the HTML spec but ARE void there, so they belong here too: omitting one
 * would make the lookbehind treat a run after its tag as a content boundary and erase
 * it, which OVER-claims (the dangerous direction). `!doctype` is excluded — it is the
 * one case-insensitive member, and it opens no content fragment either way.
 */
const VOID_ELEMENTS =
	'area|base|br|col|command|embed|hr|img|input|keygen|link|meta|param|source|track|wbr';
/** A whole tag name that is one of `VOID_ELEMENTS`, case-insensitively. */
const VOID_ELEMENT_NAME = new RegExp(`^(?:${VOID_ELEMENTS})$`, 'i');
/**
 * After a non-void, non-self-closed element/component open tag — content start. The tag
 * body tolerates `>` inside quoted attribute values (`title="a > b"`) and inside braced
 * expressions up to one nesting level (`onclick={() => (x = !x)}` — arrow handlers are
 * ubiquitous in Svelte). Deeper brace nesting or a `<` in an attr fails the lookbehind
 * and under-claims (file lands in partial/unknown → triage), never over-claims. The
 * trailing `(?<!/>)` excludes a self-closed tag, which has no content fragment.
 */
const boundary_after_open_tag = new RegExp(
	String.raw`(?<=<(?!(?:${VOID_ELEMENTS})\b)[A-Za-z][^<>"'{}]*(?:(?:"[^"]*"|'[^']*'|\{(?:[^{}]|\{[^{}]*\})*\})[^<>"'{}]*)*>)(?<!/>)[ \t\r\n]+`,
	'gi'
);
/** Before a closing tag — content end. */
const boundary_before_close_tag = /[ \t\r\n]+(?=<\/)/g;
/**
 * After a block open/branch tag `{#…}` / `{:…}` — branch fragment start. One brace-nesting
 * level is admitted for destructuring (`{#each xs as {a, b}}`); deeper nesting fails the
 * lookbehind and under-claims, never over-claims.
 */
const boundary_after_block_tag = /(?<=\{[#:](?:[^{}]|\{[^{}]*\})*\})[ \t\r\n]+/g;
/** Before a block close/branch tag `{/…}` / `{:…}` — branch fragment end. */
const boundary_before_block_tag = /[ \t\r\n]+(?=\{[:/])/g;
const erase_fragment_edges = (s: string): string =>
	s
		.replace(boundary_after_open_tag, '')
		.replace(boundary_before_close_tag, '')
		.replace(boundary_after_block_tag, '')
		.replace(boundary_before_block_tag, '');
/**
 * Erase fragment-edge runs OUTSIDE `<script>`/`<style>`; code regions pass through
 * verbatim.
 *
 * The trim is a TEMPLATE policy, so the collapse leaves code interiors alone and the
 * per-hunk arm refuses hunks overlapping them (see `CodeRegion`): their whitespace is
 * program/string bytes, and erasing tag-shaped runs inside code would let ours deleting
 * whitespace inside a STRING (`` `a <b> c` `` template literal, a CSS
 * `content: 'a <b> c'`) satisfy the equality — content loss SAFETY can't see, since it
 * counts no whitespace.
 *
 * `regions` defaults to a fresh scan so the function works on any string; callers that
 * already hold the cached regions for `s` (the whole-file arm, via
 * `enrich_detection_context`) pass them to skip the rescan.
 */
/**
 * Whitespace character count — the DIRECTION guard for every trim claim: the
 * Svelte-mirror trim only ever removes, so a side that ADDED whitespace is some other
 * reflow. Shared with `inline_sibling_newline_flow`'s composed arm above.
 */
const count_ws = (s: string): number => (s.match(/[ \t\r\n]/g) ?? []).length;
const collapse_fragment_edge_ws = (
	s: string,
	regions: CodeRegion[] = compute_code_regions(s)
): string => {
	let out = '';
	let last = 0;
	for (const r of regions) {
		out += erase_fragment_edges(s.slice(last, r.start)) + s.slice(r.start, r.end);
		last = r.end;
	}
	return out + erase_fragment_edges(s.slice(last));
};

const svelte_boundary_ws_trim: DivergencePattern = {
	id: 'svelte_boundary_ws_trim',
	description:
		'tsv trims render-free content-boundary whitespace (the Svelte-mirror trim: the compiler removes every fragment edge run at compile); prettier keeps a boundary space or expands the construct',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Inline content block-style', 'Svelte: Blocks'],
	fixtures: [
		'svelte/elements/inline_boundary_whitespace_prettier_divergence',
		'svelte/elements/inline_boundary_whitespace_misc_prettier_divergence',
		'svelte/elements/title_boundary_whitespace_prettier_divergence',
		'svelte/elements/inline_empty_long_prettier_divergence',
		'svelte/blocks/boundary_space_trim_prettier_divergence',
		'svelte/blocks/await/boundary_space_trim_prettier_divergence',
		'svelte/blocks/if/spaces_prettier_divergence',
		'svelte/blocks/if/last_block_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;

		// No file-level whitespace-only gate: each claim below carries its own
		// content-preservation proof (the collapse equality over the exact text it claims),
		// so trim hunks are claimable even in a file whose OTHER hunks carry a non-ws
		// divergence (e.g. the self-closing expansion `self_closing_nonvoid` explains) —
		// those other hunks stay unclaimed by this pattern.

		// FAMILY SIGNATURE: the two sides are IDENTICAL once every FRAGMENT-EDGE whitespace
		// run — the exact class the trim deletes (see `collapse_fragment_edge_ws` above) —
		// is removed from both, and ours carries strictly LESS whitespace (the trim only
		// removes; a diff where ours adds whitespace is some other reflow and stays
		// unclaimed). Inter-sibling runs (after `</x>`'s `>`, around `{expr}`, next to
		// text, after a void/self-closed tag) are render-SIGNIFICANT — Svelte collapses
		// them to one space, they never vanish — so they survive VERBATIM on both sides:
		// ours deleting one fails the equality and the file surfaces as unknown/partial
		// instead of `known`. A run not touching a fragment edge (a text-fill rewrap)
		// likewise survives on both sides and fails it.
		//
		// Tried WHOLE-FILE first: when the entire ours/prettier difference is this class,
		// every hunk is claimed at once — necessary, not just convenient, because the diff
		// often splits a trimmed line's removed/added forms into SEPARATE hunks around a
		// shared glued context line (`<span> hi</span>` → `<span>hi</span>` where an
		// identical glued line sits between them), leaving per-hunk pairs asymmetric.
		// A mixed file falls back to the per-hunk pair check for the trim hunks alone.
		const ours_regions = ctx.ours_code_regions ?? [];
		const prettier_regions = ctx.prettier_code_regions ?? [];
		if (
			collapse_fragment_edge_ws(ctx.prettier, prettier_regions) ===
				collapse_fragment_edge_ws(ctx.ours, ours_regions) &&
			count_ws(ctx.ours) < count_ws(ctx.prettier)
		) {
			return {
				pattern: 'svelte_boundary_ws_trim',
				confidence: 'likely',
				hunk_indices: ctx.hunks.map((h) => h.index),
				reason:
					'render-free content-boundary whitespace trimmed (Svelte-mirror trim); prettier keeps the boundary space or expands the construct'
			};
		}
		// A hunk inside a <script>/<style> region can never be a template trim — its
		// whitespace is program/string bytes — so refuse it outright. Checked per side
		// against that side's own line ranges (the regions sit at different lines when
		// the diff shifts them).
		const claimed: number[] = [];
		for (const hunk of ctx.hunks) {
			if (
				overlaps_code_region(hunk.ours_range, ours_regions) ||
				overlaps_code_region(hunk.prettier_range, prettier_regions)
			) {
				continue;
			}
			const ours_join = hunk.added_lines.join('\n');
			const prettier_join = hunk.removed_lines.join('\n');
			if (
				prettier_join !== ours_join &&
				collapse_fragment_edge_ws(prettier_join) === collapse_fragment_edge_ws(ours_join) &&
				count_ws(ours_join) < count_ws(prettier_join)
			) {
				claimed.push(hunk.index);
			}
		}
		if (claimed.length === 0) return null;

		return {
			pattern: 'svelte_boundary_ws_trim',
			confidence: 'likely',
			hunk_indices: claimed,
			reason:
				'render-free content-boundary whitespace trimmed (Svelte-mirror trim); prettier keeps the boundary space or expands the construct'
		};
	}
};

// ─── Broad patterns (run last) ──────────────────────────────────────────────

const css_url_opaque: DivergencePattern = {
	id: 'css_url_opaque',
	description: 'Unquoted url() content kept verbatim; prettier reformats inside nested parens',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: Values'],
	fixtures: ['css/values/functions/url_nested_reformat_prettier_divergence'],
	detect(ctx) {
		// A nested `(...)` inside an unquoted `url(...)` — the only place url content
		// (opaque per css-syntax §4.3.6, never re-parsed) and prettier's value
		// reformatter interact. `[^)'"]*` excludes quotes so a quoted `url("…")` — a
		// string, not opaque url content — never matches.
		const nested_url = /\burl\(\s*[^)'"]*\([^)]*\)/i;
		// Collapse whitespace immediately inside a `url(` open and before a `)` close —
		// the padding the url-token tokenizer trims (§4.3.6). A pair that becomes EQUAL
		// after this differs only in that outer padding (tsv trims it, prettier keeps
		// it — a *distinct* divergence, e.g. prettier's `url/url.css`), so it is NOT the
		// interior reformat this pattern documents; only a pair that still differs after
		// the strip (a comma/space change *inside* the nested group) is claimed.
		const strip_outer = (l: string) => l.replace(/\burl\(\s+/gi, 'url(').replace(/\s+\)/g, ')');
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;
			const { removed_lines: removed, added_lines: added } = hunk;
			// Interior reformatting is a line-for-line rewrite: the line count never
			// changes (only whitespace *inside* the url token moves). Requiring equal
			// counts + a per-line whitespace-only match excludes value-list re-wraps
			// (a line-count change — those are css_value_wrap / fill_101_boundary),
			// so this never claims a hunk whose real divergence is the wrap.
			if (removed.length === 0 || removed.length !== added.length) return false;
			let saw_interior_reformat = false;
			for (let i = 0; i < removed.length; i++) {
				// content-preservation gate: a single non-whitespace difference on any
				// line disables the detector, so it can never mask a real content change.
				if (strip_all_ws(removed[i]) !== strip_all_ws(added[i])) return false;
				if (
					nested_url.test(removed[i]) &&
					nested_url.test(added[i]) &&
					strip_outer(removed[i]) !== strip_outer(added[i])
				) {
					saw_interior_reformat = true;
				}
			}
			return saw_interior_reformat;
		});
		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_url_opaque',
				confidence: 'likely',
				hunk_indices,
				reason: 'unquoted url() content kept verbatim; prettier reformats inside the nested parens'
			};
		}
		return null;
	}
};

const css_value_wrap: DivergencePattern = {
	id: 'css_value_wrap',
	description: 'CSS property value wraps at print width',
	languages: ['css', 'svelte'],
	conformance_sections: ['CSS: Values'],
	fixtures: [
		'css/values/functions/transform_long_prettier_divergence',
		'css/values/lists/space_separated_long_wrap_prettier_divergence'
	],
	detect(ctx) {
		// Check each hunk for long CSS property values in prettier's range
		// AND verify we actually wrapped — every ours line under the limit, save one
		// with no seam to break at (the IE `filter: progid:…` value is one atom).
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			if (!is_in_css_context(hunk, ctx)) return false;
			return long_line_rewrapped(hunk, ctx, {
				line_predicate: (l) => /^\t+[\w-]+:\s*.+/.test(l)
			});
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'css_value_wrap',
				confidence: 'likely',
				hunk_indices,
				reason: 'CSS property value wraps at print width'
			};
		}
		return null;
	}
};

const fill_101_boundary: DivergencePattern = {
	id: 'fill_101_boundary',
	description: 'Prettier allows lines to exceed print width, we break',
	languages: ['svelte', 'typescript', 'css'],
	conformance_sections: ['CSS: Layout', 'CSS: Values', 'Svelte/HTML', 'TypeScript'],
	fixtures: [
		'css/values/lists/comma_separated_greedy_fill_prettier_divergence',
		'css/values/lists/comma_space_separated_long_prettier_divergence',
		'svelte/elements/inline_element_fill_long_prettier_divergence',
		'svelte/elements/inline_component_fill_long_prettier_divergence',
		'svelte/elements/fill_expr_travel_boundary_long_prettier_divergence',
		'svelte/elements/fill_after_inline_prettier_divergence',
		'svelte/elements/fill_multiple_expr_long_prettier_divergence',
		'svelte/elements/block_multiline_attrs_content_hug_prettier_divergence',
		'svelte/attributes/multiline_value_inline_long_prettier_divergence'
	],
	detect(ctx) {
		const prettier_lines = ctx.prettier_lines!;
		let longest_prettier_overflow = 0;

		// A hunk matches when prettier ran to (or past) print width here and ours spent
		// every break it had — holding the limit everywhere it could, and overrunning only
		// on a line with no seam (a glued comment+word unit is one such atom). One walk of
		// the prettier lines answers both the gate and the reason string: the widest line
		// IS the widest overflow once it clears the limit.
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const p_lines = prettier_lines_in_hunk(prettier_lines, hunk);
			const widest_prettier = p_lines.reduce((w, l) => Math.max(w, visual_width(l)), 0);
			// >= PRINT_WIDTH: includes lines at exactly print width, since the divergence
			// is that prettier fills right up to the limit while we break earlier.
			if (widest_prettier < PRINT_WIDTH) return false;
			if (!ours_spent_every_break(hunk, overrun_regime(hunk, ctx))) return false;

			longest_prettier_overflow = Math.max(longest_prettier_overflow, widest_prettier);
			return true;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'fill_101_boundary',
				confidence: 'likely',
				hunk_indices,
				reason: `Prettier allows ${longest_prettier_overflow} chars, we break at print width`
			};
		}
		return null;
	}
};

const comment_position: DivergencePattern = {
	id: 'comment_position',
	description: 'Comment preserved where user placed it (Prettier relocates)',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript: Comments', 'Svelte: Attributes'],
	fixtures: [
		// TypeScript comments
		'typescript/statements/switch/empty_comment_prettier_divergence',
		'typescript/statements/switch/case_block_comment_prettier_divergence',
		'typescript/statements/switch/discriminant_trailing_comment_prettier_divergence',
		'typescript/statements/for/empty_clauses_comment_prettier_divergence',
		'typescript/statements/for/of_line_comment_prettier_divergence',
		'typescript/statements/do_while/open_paren_comment_prettier_divergence',
		'typescript/statements/try/catch_between_comment_prettier_divergence',
		'typescript/statements/try/line_comment_absorbed_prettier_divergence',
		'typescript/statements/labeled/comment_prettier_divergence',
		'typescript/statements/do_while/line_before_while_comment_prettier_divergence',
		// TypeScript chain comments
		'typescript/expressions/calls/chained/trailing_member_comment_prettier_divergence',
		// Call open paren `(` trailing comment kept on the `(` line
		'typescript/expressions/calls/open_paren_comment_prettier_divergence',
		'typescript/expressions/calls/chain_open_paren_comment_prettier_divergence',
		'typescript/expressions/calls/new_open_paren_comment_prettier_divergence',
		// Object/array literal + block body open-delimiter trailing comment kept on the delimiter line
		'typescript/expressions/objects/open_brace_comment_prettier_divergence',
		'typescript/expressions/arrays/open_bracket_comment_prettier_divergence',
		'typescript/statements/block_open_brace_comment_prettier_divergence',
		// Type-parameter `<` + function/constructor-type `(` open-delimiter trailing comment kept on the delimiter line
		'typescript/types/type_params/open_angle_comment_prettier_divergence',
		'typescript/types/function_type/open_paren_comment_prettier_divergence',
		// Object/array destructuring pattern open-delimiter trailing comment kept on the delimiter line
		'typescript/expressions/destructuring/object_open_brace_comment_prettier_divergence',
		'typescript/expressions/destructuring/array_open_bracket_comment_prettier_divergence',
		// Namespace/module body open-delimiter trailing comment kept on the delimiter line
		'typescript/declarations/namespace/open_brace_comment_prettier_divergence',
		// Class/interface/enum body open-delimiter trailing comment kept on the delimiter line
		'typescript/statements/class/open_brace_comment_prettier_divergence',
		'typescript/statements/interface/open_brace_comment_prettier_divergence',
		'typescript/declarations/enum/open_brace_comment_prettier_divergence',
		// Type literal open-delimiter trailing comment kept on the delimiter line
		'typescript/types/type_literal_open_brace_comment_prettier_divergence',
		// Import/export specifier braces open-delimiter trailing comment kept on the delimiter line
		'typescript/modules/imports/open_brace_comment_prettier_divergence',
		'typescript/modules/exports/open_brace_comment_prettier_divergence',
		// Tuple type open-delimiter trailing comment kept on the delimiter line
		'typescript/types/tuple/open_bracket_comment_prettier_divergence',
		// Type-argument list open-delimiter trailing comment kept on the delimiter line (multi-arg)
		'typescript/types/type_argument_open_angle_comment_prettier_divergence',
		// Call/`new`-expression type-argument list open-delimiter trailing comment kept on the delimiter line (multi-arg)
		'typescript/expressions/calls/type_args_open_angle_comment_prettier_divergence',
		// Retained parenthesized union member: block comment kept inside the parens
		'typescript/types/union_intersection_retained_paren_comment_prettier_divergence',
		// Retained parenthesized union FIRST member: leading line comment kept inside the parens
		'typescript/types/union_intersection_retained_paren_leading_line_comment_prettier_divergence',
		// Retained parenthesized intersection member: block comment kept inside the parens
		'typescript/types/retained_paren_intersection_member_comment_prettier_divergence',
		// Import/export keyword-to-braces comments
		'typescript/modules/imports/empty_keyword_comment_prettier_divergence',
		'typescript/modules/exports/empty_keyword_comment_prettier_divergence',
		'typescript/modules/imports/empty_type_keyword_comment_prettier_divergence',
		'typescript/modules/exports/empty_type_keyword_comment_prettier_divergence',
		'typescript/modules/imports/type_keyword_comment_prettier_divergence',
		'typescript/modules/exports/type_keyword_comment_prettier_divergence',
		'typescript/modules/imports/default_keyword_comment_prettier_divergence',
		'typescript/modules/imports/namespace_keyword_comment_prettier_divergence',
		'typescript/modules/exports/all_keyword_comment_prettier_divergence',
		'typescript/modules/exports/all_namespace_keyword_comment_prettier_divergence',
		// Binding/specifiers-to-`from` gap comments
		'typescript/modules/imports/from_comment_prettier_divergence',
		'typescript/modules/exports/from_comment_prettier_divergence',
		// Import-attributes header (source-to-`with`, `with`-to-`{`) gap comments
		'typescript/modules/imports/with_keyword_comment_prettier_divergence',
		// Sequence operand outer-edge comments float out of the sequence parens
		// (call context matches prettier's fixed point; statement context keeps the
		// trailing comment before `;`)
		'typescript/expressions/sequence/operand_edge_comment_prettier_divergence'
		// NOTE: the Svelte `expr_trailing` / `debug_comment` fixtures are NOT
		// claimed here. Prettier DROPS those comments, so they fail this pattern's
		// "comment exists as a whole line in BOTH outputs" content guard by design
		// (loosening it would let a dropped comment be masked as `known` — see the
		// safety reclassification in corpus_compare_format.ts). They are an uncovered
		// "we preserve, Prettier drops" divergence, not a relocation, and surface
		// in `divergence:audit` as uncovered rather than being falsely claimed.
	],
	detect(ctx) {
		const js_comment_pattern = /\/\/|\/\*|\*\//;
		const ours_lines = ctx.ours_lines!;
		const prettier_lines = ctx.prettier_lines!;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const added_comment_lines = hunk.added_lines.filter((l) => js_comment_pattern.test(l));
			const removed_comment_lines = hunk.removed_lines.filter((l) => js_comment_pattern.test(l));

			// Case 3: Comment-driven STRUCTURAL relocation. Some sanctioned
			// comment-position divergences relocate a comment whose text is identical
			// in both outputs, so the diff aligns it as a CONTEXT (same) line and the
			// hunk carries only the structural reshape it triggered (empty-`switch`
			// discriminant parens, the `} else {` split, a member chain breaking
			// before a trailing-member comment). The comment is then NOT inside the
			// hunk — it borders it.
			//
			// Claim such a hunk only when a whole-comment-line is the IMMEDIATE border
			// of the hunk in BOTH outputs, that comment text exists as a whole comment
			// line in BOTH (the content guard: a comment prettier or ours DROPPED can
			// never satisfy "exists as a whole line in both", so a data-loss is never
			// masked — the same guarantee Case 1/2 rely on), AND the comment genuinely
			// RELOCATED: both its immediate neighbors differ between the two outputs.
			// The relocation check is what separates a true position divergence (the
			// comment landed in a different syntactic container — empty-`switch`
			// parens vs body, before vs after `else`, mid-chain vs after `=`) from a
			// STABLE comment that merely borders a width re-wrap (where one neighbor —
			// e.g. a blank line or the unchanged statement above — stays identical).
			if (added_comment_lines.length === 0 && removed_comment_lines.length === 0) {
				const ours_border = border_comment_contents(ours_lines, hunk.ours_range);
				const prettier_border = border_comment_contents(prettier_lines, hunk.prettier_range);
				if (ours_border.length === 0 || prettier_border.length === 0) return false;
				const prettier_border_set = new Set(prettier_border);
				return ours_border.some((text) => {
					if (text.length < 3 || !prettier_border_set.has(text)) return false;
					if (
						!comment_line_exists_in_output(ctx.ours, text) ||
						!comment_line_exists_in_output(ctx.prettier, text)
					)
						return false;
					// Relocation evidence: both neighbors of the comment differ AND
					// neither neighbor merely BEGINS THE SAME ELEMENT as its counterpart
					// (which would be a stable comment bordering a width re-wrap of the
					// element it precedes, not a relocation). A genuine relocation lands
					// the comment among entirely different tokens on both sides.
					const o = comment_line_neighbors(ours_lines, text);
					const p = comment_line_neighbors(prettier_lines, text);
					return (
						o !== null &&
						p !== null &&
						o.prev !== p.prev &&
						o.next !== p.next &&
						!lines_begin_same_element(o.prev, p.prev) &&
						!lines_begin_same_element(o.next, p.next)
					);
				});
			}

			// Case 1: Comment on one side only — verify it was MOVED (appears as a
			// WHOLE comment line in the other side's output), not incidentally
			// included by reformatting. Whole-comment matching (not the looser
			// prefix-substring form) keeps the text from matching inside a string
			// literal, a longer comment, or a JSDoc continuation — which directly
			// feeds the safety reclassification, so it must not over-match.
			if (added_comment_lines.length > 0 && removed_comment_lines.length === 0) {
				return added_comment_lines.some((l) => {
					const text = extract_comment_content(l);
					return text.length >= 3 && comment_line_exists_in_output(ctx.prettier, text);
				});
			}
			if (removed_comment_lines.length > 0 && added_comment_lines.length === 0) {
				return removed_comment_lines.some((l) => {
					const text = extract_comment_content(l);
					return text.length >= 3 && comment_line_exists_in_output(ctx.ours, text);
				});
			}

			// Case 2: Both sides have comments — verify the comment TEXT overlaps
			// AND the hunk is primarily about comment repositioning (non-comment
			// content should be similar). This prevents claiming hunks where the
			// real diff is code layout and comments are incidentally present.
			//
			// A line may carry SEVERAL line comments once prettier merges them
			// (`a // c1 // c2`), so each line contributes every comment text on it —
			// see `extract_line_comment_contents`. Without that split the merged side
			// reads as one comment named `c1 // c2`, overlapping nothing, and the
			// hunk goes unclaimed even though its single-comment sibling is claimed.
			const comment_texts = (line: string): string[] => {
				const line_comments = extract_line_comment_contents(line);
				return line_comments.length > 0 ? line_comments : [extract_comment_content(line)];
			};
			const added_texts = added_comment_lines.flatMap(comment_texts).sort();
			const removed_texts = removed_comment_lines.flatMap(comment_texts).sort();

			// Comment content must overlap (at least some comments have same text)
			const added_set = new Set(added_texts);
			const has_overlap = removed_texts.some((t) => added_set.has(t));
			if (!has_overlap) return false;

			// Lines must differ (the comment moved positions)
			const lines_differ =
				added_comment_lines.length !== removed_comment_lines.length ||
				added_comment_lines.some((l, i) => l !== removed_comment_lines[i]);
			if (!lines_differ) return false;

			// Non-comment content must be similar — strip comments from both sides
			// and compare the trimmed non-empty lines. If the code itself changed
			// significantly, this is a formatting bug, not a comment position divergence.
			const strip_comments = (line: string) =>
				line
					.replace(/\/\/.*$/, '')
					.replace(/\/\*.*?\*\//g, '')
					.trim();
			const added_code = hunk.added_lines
				.map(strip_comments)
				.filter((l) => l.length > 0)
				.sort();
			const removed_code = hunk.removed_lines
				.map(strip_comments)
				.filter((l) => l.length > 0)
				.sort();

			// If non-comment content is identical (same set of trimmed lines),
			// the hunk is purely about comment positioning — claim it.
			if (
				added_code.length === removed_code.length &&
				added_code.every((l, i) => l === removed_code[i])
			) {
				return true;
			}

			// Fallback: when comment relocation also reformats the surrounding
			// code structure (e.g., Prettier absorbs `while (a) /* c */ {}` into
			// `while (a) {\n  /* c */\n}`, splitting one line into three), the
			// line-by-line check fails. Join non-comment code in document order
			// and compare whitespace-normalized to handle these cases.
			// Cap at 100 chars to avoid masking real formatting bugs in longer code.
			const added_code_unsorted = hunk.added_lines.map(strip_comments).filter((l) => l.length > 0);
			const removed_code_unsorted = hunk.removed_lines
				.map(strip_comments)
				.filter((l) => l.length > 0);
			const normalize = (lines: string[]) => lines.join('').replace(/\s+/g, '');
			const normalized_added = normalize(added_code_unsorted);
			const normalized_removed = normalize(removed_code_unsorted);
			if (normalized_added.length <= 100 && normalized_added === normalized_removed) {
				return true;
			}

			// Fallback: a preserved line comment inside a parenthesized
			// union/intersection member forces that member to expand to its broken
			// leading-`|`/`&` form (the retained-paren-union-line-comment
			// divergence), while Prettier keeps it inline and relocates the comment.
			// The expansion keeps the parens and only rearranges the inner
			// separator layout — strip comments, separators (`|`/`&`), and
			// whitespace from both sides (KEEP parens, so a genuine paren-wrapping
			// reformat with incidental comments is not equalized). If the remaining
			// content is identical AND ours did not DROP a separator (ours `|`/`&`
			// count >= prettier's — the expansion only ever ADDS them), the hunk is
			// purely comment-driven union/intersection layout. The separator-count
			// guard keeps a genuine dropped-`|`/`&` (content loss) from being masked.
			const strip_layout = (lines: string[]) =>
				lines
					.map(strip_comments)
					.join('')
					.replace(/[|&\s]/g, '');
			const count_separators = (lines: string[]) =>
				lines.map(strip_comments).join('').match(/[|&]/g)?.length ?? 0;
			const layout_added = strip_layout(hunk.added_lines);
			if (
				layout_added.length > 0 &&
				layout_added === strip_layout(hunk.removed_lines) &&
				count_separators(hunk.added_lines) >= count_separators(hunk.removed_lines)
			) {
				return true;
			}

			// If non-comment content differs, this is likely a code layout change
			// with incidental comments. Don't claim.
			return false;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'comment_position',
				confidence: 'likely',
				hunk_indices,
				reason: 'Comment preserved where user placed it (Prettier relocates)'
			};
		}
		return null;
	}
};

const single_type_param_comma: DivergencePattern = {
	id: 'single_type_param_comma',
	description:
		'Single unconstrained arrow type param stays bare `<T>`; prettier-in-Svelte forces `<T,>`',
	languages: ['svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: [
		'typescript/expressions/arrow/generic/single_type_param_prettier_divergence',
		'typescript/typescript_specific/generics/const_type_param_arrow_prettier_divergence'
	],
	detect(ctx) {
		// Svelte only: prettier force-adds the JSX-disambiguating comma to a single
		// unconstrained arrow type param when it has no `.ts` filepath — exactly the
		// embedded-Svelte case. On the pure-.ts path prettier strips it, so tsv and
		// prettier agree and there is nothing to detect.
		if (ctx.language !== 'svelte') return null;

		// Prettier: `<T,>` / `<T = string,>` / `<const T,>` — a single type param (no
		// interior `<`, `>`, or `,`) immediately followed by `,>` on the same line. A
		// wrapped multi-line list puts the comma and `>` on different lines, so it can't
		// match here (and tsv emits that trailing comma too — not a divergence).
		const prettier_comma = /<([^<>,\n]+),>/;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			for (const removed of hunk.removed_lines) {
				const m = prettier_comma.exec(removed);
				if (!m) continue;
				// Ours has the same construct without the disambiguating comma.
				const bare = `<${m[1]}>`;
				if (hunk.added_lines.some((added) => added.includes(bare))) return true;
			}
			return false;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'single_type_param_comma',
				confidence: 'certain',
				hunk_indices,
				reason:
					'Single unconstrained arrow type param stays bare `<T>` (tsv emits no JSX); prettier-in-Svelte forces `<T,>`'
			};
		}
		return null;
	}
};

const block_comment_chain: DivergencePattern = {
	id: 'block_comment_chain',
	description: 'Block comment spacing in member chain normalization',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript: Comments'],
	fixtures: ['typescript/expressions/calls/chained/block_comment_chain_prettier_divergence'],
	detect(ctx) {
		if (ctx.language !== 'typescript' && ctx.language !== 'svelte') return null;

		// Prettier intermediate: `a/* comment */ .b` (space before dot)
		// Ours/stable:           `a /* comment */.b` (no space before dot)
		// One side has `*/ .` and the other has `*/.` — different comment-dot spacing
		const comment_space_dot = /\*\/\s+\./;
		const comment_dot = /\*\/\./;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const prettier_spaced = hunk.removed_lines.some((l) => comment_space_dot.test(l));
			const ours_compact = hunk.added_lines.some((l) => comment_dot.test(l));
			if (prettier_spaced && ours_compact) return true;
			// Reverse direction (ours spaced, prettier compact)
			const ours_spaced = hunk.added_lines.some((l) => comment_space_dot.test(l));
			const prettier_compact = hunk.removed_lines.some((l) => comment_dot.test(l));
			return ours_spaced && prettier_compact;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'block_comment_chain',
				confidence: 'likely',
				hunk_indices,
				reason:
					'Block comment spacing in member chain differs (normalization-only, both reach same stable output)'
			};
		}
		return null;
	}
};

const jsdoc_type_cast_parens: DivergencePattern = {
	id: 'jsdoc_type_cast_parens',
	description: 'JSDoc type cast parens preserved (prettier-TS strips)',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['JSDoc / paren semantics'],
	fixtures: ['typescript/syntax/comments/jsdoc_type_cast_ts_prettier_divergence'],
	detect(ctx) {
		// JSDoc type casts (`/** @type {T} */ (expr)`) are a TypeScript assertion
		// whose parens are semantically required. tsv preserves them everywhere;
		// prettier's oxc-ts backend strips them in TS contexts (`.ts`, `lang="ts"`).
		// In plain-JS `<script>` prettier preserves too, so that's a match — only
		// the TS-context direction (ours keeps / prettier drops) is a divergence.
		if (ctx.language !== 'typescript' && ctx.language !== 'svelte') return null;

		// We keep parens: /** @type {T} */ (expr)
		// Prettier (oxc-ts) strips them: /** @type {T} */ expr
		const jsdoc_cast_with_parens = /@(?:type|satisfies)\s*\{[^}]*\}\s*\*\/\s*\(/;
		const jsdoc_cast_without_parens = /@(?:type|satisfies)\s*\{[^}]*\}\s*\*\/\s*[^(]/;

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const prettier_without_parens = hunk.removed_lines.some((l) =>
				jsdoc_cast_without_parens.test(l)
			);
			const ours_with_parens = hunk.added_lines.some((l) => jsdoc_cast_with_parens.test(l));
			return prettier_without_parens && ours_with_parens;
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'jsdoc_type_cast_parens',
				confidence: 'certain',
				hunk_indices,
				reason: 'JSDoc type cast parens preserved (required for the cast; prettier-TS strips)'
			};
		}
		return null;
	}
};

/**
 * One run of quasi text on one output line — the part of a template literal's body that
 * is string content, never formatted — with the delimiters on either side of it.
 *
 * `line` on a side means the run reaches that end of the line; otherwise the run is
 * bounded by the template's own `` ` `` or by an interpolation's `${` / `}`.
 */
interface QuasiRun {
	text: string;
	left: 'line' | '`' | '}';
	right: 'line' | '`' | '${';
}

/** What [`scan_template_body`] learned about a template literal's lines. */
interface TemplateBodyScan {
	/** The line holding the closing `` ` ``. */
	close_line: number;
	/** The closing `` ` ``'s column on `close_line`. */
	close_col: number;
	/** The quasi runs of each line from the opener's to the closer's, keyed by line index. */
	runs: Map<number, QuasiRun[]>;
	/** Each interpolation's code between `${` and `}`, byte for byte, line breaks as `\n`. */
	codes: string[];
}

/**
 * Walk a template literal from the opening `` ` `` at `lines[line][col]` to its closing
 * one, splitting each line into the quasi text runs that hold verbatim source and
 * collecting each interpolation's code.
 *
 * Fails closed (null) on anything it cannot read with certainty: a nested template, a
 * comment or a string left open across a line inside an interpolation, or no closer.
 * Callers treat null as "not this divergence", so an unread shape is never claimed.
 */
function scan_template_body(lines: string[], line: number, col: number): TemplateBodyScan | null {
	const runs = new Map<number, QuasiRun[]>();
	const codes: string[] = [];
	let code = '';
	let in_quasi = true;
	let depth = 0;
	let left: QuasiRun['left'] = '`';
	for (let l = line; l < lines.length; l++) {
		const text = lines[l];
		const line_runs: QuasiRun[] = [];
		runs.set(l, line_runs);
		let start = l === line ? col + 1 : 0;
		if (l !== line && in_quasi) left = 'line';
		let quote: string | null = null;
		for (let i = start; i < text.length; i++) {
			const c = text[i];
			if (in_quasi) {
				if (c === '\\') {
					i++;
				} else if (c === '`') {
					line_runs.push({ text: text.slice(start, i), left, right: '`' });
					return { close_line: l, close_col: i, runs, codes };
				} else if (c === '$' && text[i + 1] === '{') {
					line_runs.push({ text: text.slice(start, i), left, right: '${' });
					in_quasi = false;
					depth = 1;
					i++;
					start = i + 1;
					code = '';
				}
			} else if (quote !== null) {
				if (c === '\\') i++;
				else if (c === quote) quote = null;
			} else if (c === "'" || c === '"') {
				quote = c;
			} else if (c === '`' || (c === '/' && (text[i + 1] === '/' || text[i + 1] === '*'))) {
				return null;
			} else if (c === '{') {
				depth++;
			} else if (c === '}' && --depth === 0) {
				codes.push(code + text.slice(start, i));
				in_quasi = true;
				left = '}';
				start = i + 1;
			}
		}
		if (quote !== null) return null;
		if (in_quasi) line_runs.push({ text: text.slice(start), left, right: 'line' });
		else code += text.slice(start) + '\n';
	}
	return null;
}

/** A scanned template's quasi strings in order, each whole, its line breaks included. */
function quasis_of(scan: TemplateBodyScan): string[] {
	const out: string[] = [];
	let current = '';
	for (const l of [...scan.runs.keys()].sort((a, b) => a - b)) {
		for (const run of scan.runs.get(l)!) {
			current = run.left === 'line' ? current + '\n' + run.text : run.text;
			if (run.right !== 'line') out.push(current);
		}
	}
	return out;
}

/** A template opener: the backtick at `lines[line][col]`, its matched tag (backtick included). */
interface TemplateOpener {
	line: number;
	col: number;
	tag: string;
}

/**
 * Whether the backtick at `line[col]` can open a template: an even count of unescaped
 * backticks ahead of it on its line. An odd count makes it a closer, like the one ending
 * `` `${name}.css` `` — whose text before the backtick reads like a `css` tag.
 */
function is_opener_backtick(line: string, col: number): boolean {
	let count = 0;
	for (let i = 0; i < col; i++) {
		if (line[i] === '\\') i++;
		else if (line[i] === '`') count++;
	}
	return count % 2 === 0;
}

/** Every backtick in `lines` that opens a template `tag` names, in document order. */
function template_openers(lines: string[], tag: RegExp): TemplateOpener[] {
	const out: TemplateOpener[] = [];
	for (let l = 0; l < lines.length; l++) {
		const line = lines[l];
		for (let c = line.indexOf('`'); c !== -1; c = line.indexOf('`', c + 1)) {
			if (!is_opener_backtick(line, c)) continue;
			const m = tag.exec(line.slice(0, c + 1));
			if (m) out.push({ line: l, col: c, tag: m[0] });
		}
	}
	return out;
}

/** A template's identity for the source match: its tag and its whole quasi strings. */
function template_key(tag: string, scan: TemplateBodyScan): string {
	return JSON.stringify([tag, quasis_of(scan)]);
}

/**
 * The `template_key` of every template in `source_lines` whose opener `tag` matches, in
 * document order (`null` for one the scan cannot read) — the template at the same
 * ordinal in ours, kept verbatim, must equal it exactly. Formatting never adds or drops
 * a template, so the ordinal pairs each ours template with its own source.
 */
function source_template_keys(source_lines: string[], tag: RegExp): Array<string | null> {
	return template_openers(source_lines, tag).map((o) => {
		const scan = scan_template_body(source_lines, o.line, o.col);
		return scan && template_key(o.tag, scan);
	});
}

/**
 * The template literal enclosing (or opening on) line `from`: walk up to the first line
 * holding a backtick, and accept it only when its LAST backtick is an opener (by
 * `is_opener_backtick`) that `tag` matches (`tag` is anchored at the backtick, `` …` $``).
 * Anything else there — a closer, a nested template — means the hunk is not inside a
 * recognized template.
 */
function enclosing_template_opener(
	lines: string[],
	from: number,
	tag: RegExp
): TemplateOpener | null {
	for (let l = from; l >= 0; l--) {
		const col = lines[l].lastIndexOf('`');
		if (col === -1) continue;
		if (!is_opener_backtick(lines[l], col)) return null;
		const m = tag.exec(lines[l].slice(0, col + 1));
		return m ? { line: l, col, tag: m[0] } : null;
	}
	return null;
}

/**
 * Whether interpolation code `ours` is prettier's `prettier` up to layout. One line on
 * both sides: byte for byte. Multi-line on both: line by line after trimming, so only
 * indentation moves (a blank line or a re-spaced string stays visible). One line against
 * several: equal outside strings with whitespace stripped.
 */
function interpolation_code_matches(ours: string, prettier: string): boolean {
	const ours_multi = ours.includes('\n');
	const prettier_multi = prettier.includes('\n');
	if (!ours_multi && !prettier_multi) return ours === prettier;
	if (ours_multi && prettier_multi) {
		const ours_rows = ours.split('\n');
		const prettier_rows = prettier.split('\n');
		return (
			ours_rows.length === prettier_rows.length &&
			ours_rows.every((row, i) => row.trim() === prettier_rows[i].trim())
		);
	}
	return strip_ws_outside_strings(ours) === strip_ws_outside_strings(prettier);
}

/**
 * Whether `hunk` lies wholly inside one recognized tagged template on BOTH sides and
 * moves nothing but whitespace — the shape of a divergence where prettier re-lays a
 * template body tsv keeps verbatim.
 *
 * The opener may be above the hunk or on its first line (prettier may move the body
 * off the tag's line); the closer may be inside it. The non-whitespace text must be
 * equal (prettier only moved whitespace), and — because that comparison cannot see
 * whitespace that is string content or code spacing — three byte-for-byte checks
 * make a tsv bug inside the template unclaimable:
 *   1. the opener line up to its backtick and the closer line from its backtick are
 *      prettier's (code ahead of the tag and after the template);
 *   2. every interpolation is prettier's code up to layout (`interpolation_code_matches`
 *      — tsv formats that code as prettier does);
 *   3. the template's tag and whole quasi strings, line breaks included, are those of
 *      the source template at the same ordinal (`source_keys`) — so no blank line,
 *      quasi space or table row moves, and no sibling template can vouch for it.
 */
function template_body_reflowed(
	hunk: DiffHunk,
	ctx: DetectionContext,
	tag: RegExp,
	source_keys: () => Array<string | null>
): boolean {
	if (!hunk.ours_range || !hunk.prettier_range) return false;
	const ours_lines = ctx.ours_lines!;
	const prettier_lines = ctx.prettier_lines!;

	const ours_open = enclosing_template_opener(ours_lines, hunk.ours_range.start, tag);
	const prettier_open = enclosing_template_opener(prettier_lines, hunk.prettier_range.start, tag);
	if (!ours_open || !prettier_open || ours_open.tag !== prettier_open.tag) return false;
	const ours_scan = scan_template_body(ours_lines, ours_open.line, ours_open.col);
	const prettier_scan = scan_template_body(prettier_lines, prettier_open.line, prettier_open.col);
	if (!ours_scan || !prettier_scan) return false;
	if (hunk.ours_range.end > ours_scan.close_line) return false;
	if (hunk.prettier_range.end > prettier_scan.close_line) return false;

	const removed = strip_all_ws(hunk.removed_lines.join(''));
	if (removed === '' || removed !== strip_all_ws(hunk.added_lines.join(''))) return false;

	const ours_head = ours_lines[ours_open.line].slice(0, ours_open.col + 1);
	if (ours_head !== prettier_lines[prettier_open.line].slice(0, prettier_open.col + 1)) {
		return false;
	}
	const ours_tail = ours_lines[ours_scan.close_line].slice(ours_scan.close_col);
	if (ours_tail !== prettier_lines[prettier_scan.close_line].slice(prettier_scan.close_col)) {
		return false;
	}
	const ours_codes = ours_scan.codes;
	const prettier_codes = prettier_scan.codes;
	if (ours_codes.length !== prettier_codes.length) return false;
	if (!ours_codes.every((o, i) => interpolation_code_matches(o, prettier_codes[i]))) return false;

	const ordinal = template_openers(ours_lines, tag).findIndex(
		(o) => o.line === ours_open.line && o.col === ours_open.col
	);
	return ordinal !== -1 && source_keys()[ordinal] === template_key(ours_open.tag, ours_scan);
}

/** The source's lines, split on every line terminator tsv's format folds to `\n`. */
function source_lines_of(ctx: DetectionContext): string[] {
	return ctx.source.split(/\r\n|\r|\n/);
}

const template_embedded_verbatim: DivergencePattern = {
	id: 'template_embedded_verbatim',
	description:
		'Tagged/decorator template body kept verbatim; prettier reformats the embedded language',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript: Template Literals'],
	fixtures: [
		'typescript/expressions/literals/template/embedded_language_verbatim_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'typescript' && ctx.language !== 'svelte') return null;

		// Prettier's `embeddedLanguageFormatting` reformats a tagged template whose tag it
		// recognizes as an embedded language (html/css/graphql/gql) — collapsing embedded
		// HTML whitespace, expanding embedded CSS onto its own lines. tsv keeps the body
		// verbatim. Prettier-side signal (this is a prettier-side-only divergence — tsv does
		// nothing): prettier reflowed a recognized-tag template, and ours kept a one-line
		// `tag`…`` form prettier did not reproduce.
		const embedded_tag_template = /\b(?:html|css|graphql|gql)`/;
		// The same tag set, anchored at the opener's backtick for the enclosing-opener arm.
		// `(?<![\w$.])` like the jest tag, not `\b`: prettier wants an Identifier tag, and a
		// closer such as `` `${dir}/index.html` `` must not read as one.
		const embedded_tag_opener = /(?<![\w$.])(?:html|css|graphql|gql)`$/;
		let keys: Array<string | null> | null = null;
		const source_keys = () =>
			(keys ??= source_template_keys(source_lines_of(ctx), embedded_tag_opener));

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			const prettier_reflowed = hunk.removed_lines.some((l) => embedded_tag_template.test(l));
			const ours_verbatim = hunk.added_lines.some(
				(l) => embedded_tag_template.test(l) && !hunk.removed_lines.includes(l)
			);
			if (prettier_reflowed && ours_verbatim) return true;

			// Enclosing-opener arm: prettier re-indented (or re-spaced) the body of a
			// recognized-tag template whose opener sits above the hunk, so only body
			// whitespace moved and the tag is in the context.
			return template_body_reflowed(hunk, ctx, embedded_tag_opener, source_keys);
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'template_embedded_verbatim',
				confidence: 'certain',
				hunk_indices,
				reason:
					'Tagged-template body kept verbatim (prettier reformats the embedded html/css/graphql language; tsv does no embedded formatting)'
			};
		}
		return null;
	}
};

const jest_each_table: DivergencePattern = {
	id: 'jest_each_table',
	description:
		'jest-each table body kept verbatim; prettier re-aligns (and re-indents) the `|` table',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript: Template Literals'],
	fixtures: ['typescript/expressions/literals/template/jest_each_table_prettier_divergence'],
	detect(ctx) {
		// conformance_prettier_ts.md §jest-each tables: prettier's `isJestEachTemplateLiteral`
		// re-aligns a `describe`/`it`/`test` `.each` table; tsv keeps every tagged template's
		// quasi as authored. The tag mirrors prettier's test exactly — an Identifier object
		// (`[fx]?(describe|it|test)`, optionally `.only`/`.skip`), so `(?<![\w$.])` and not
		// `\b`: `foo.describe.each` is an ordinary tagged template to prettier.
		const jest_each_opener = /(?<![\w$.])[fx]?(?:describe|it|test)(?:\.(?:only|skip))?\.each`$/;
		if (!ctx.ours.includes('.each`')) return null;
		let keys: Array<string | null> | null = null;
		const source_keys = () =>
			(keys ??= source_template_keys(source_lines_of(ctx), jest_each_opener));

		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) =>
			template_body_reflowed(hunk, ctx, jest_each_opener, source_keys)
		);

		if (hunk_indices.length > 0) {
			return {
				pattern: 'jest_each_table',
				confidence: 'certain',
				hunk_indices,
				reason:
					'jest-each table kept verbatim (prettier re-aligns describe/it/test .each tables; tsv keeps tagged-template quasi text as authored)'
			};
		}
		return null;
	}
};

const field_key_quoted: DivergencePattern = {
	id: 'field_key_quoted',
	description:
		'Quoted class field key kept; prettier unquotes an auto-accessor or abstract field key, and every field key of a `.js` file or a Svelte template expression',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: [
		'typescript/declarations/class/field_key_quoted_accessor_abstract_prettier_divergence'
	],
	// Keeping the quotes only keeps a `'` pair, a char SAFETY already excludes, so this
	// pattern never moves the semantic char count — `may_alter_char_frequency` stays false.
	detect(ctx) {
		if (ctx.language !== 'typescript' && ctx.language !== 'svelte') return null;

		// tsv keeps a quoted class FIELD key quoted. Prettier's TypeScript parsers keep a
		// plain field's quotes too, so the only hunks are the field forms its guard misses:
		//
		// - keyword arm — an auto-accessor or an abstract field (`accessor 'a': T` →
		//   `accessor a: T`, `abstract 'a': T` → `abstract a: T`), under any other modifier
		//   and an inline decorator. The `accessor` / `abstract` keyword is what makes the
		//   line a class member, so any FIELD tail is accepted — `:`, `=` or `;`, behind an
		//   optional `?` / `!` — and a method's `(` is not (`abstract 'm'?(): void;`).
		// - bare arm — a `.js` file or a Svelte template expression, where prettier unquotes
		//   every field key (`'a' = 1;` → `a = 1;`, `'b';` → `b;`, under `static`). Nothing
		//   on the line says "class", so the arm takes only the JavaScript field tails (`=`
		//   or a bare `;`) and requires the line to END in `;` — an annotated field of a
		//   template expression (`'a': T;`) is left unexplained rather than taken on a tail
		//   an interface or type-literal member shares.
		//
		// Both arms anchor the quoted key at line start. That alone does not make the string
		// a key — a string VALUE opens its own line whenever an assignment breaks after its
		// `=` — so the proof is the pair: prettier's line must be tsv's line with the key's
		// quotes dropped and nothing else moved. The bare arm's `;` is what excludes the
		// same-direction enum case (prettier unquotes an enum member key, tsv keeps it; a
		// member ends in `,` or nothing) — a separate, uncataloged difference this pattern
		// must not absorb. An object property and an annotated type member carry `:` and a
		// method key `(`, so none of them reaches the bare arm; a type member with no
		// annotation (`'a';`) is the one line that shares a bare field's shape, and it is
		// kept out only by both formatters unquoting it. ASCII identifiers only.
		const decorators = '(?:@[\\w$.]+(?:\\([^)]*\\))?\\s+)*';
		const modifier =
			'(?:static|readonly|public|private|protected|declare|abstract|accessor|override)';
		// Captures: the line up to the key, the modifier run, the key, the rest of the line.
		const keyword_field_key = new RegExp(
			`^(\\s*${decorators}((?:${modifier}\\s+)+))'([A-Za-z_$][A-Za-z0-9_$]*)'(\\s*[?!]?\\s*(?:[:=;].*)?)$`
		);
		// Captures: the line up to the key, the key, the rest of the line.
		const bare_field_key = /^(\s*(?:static\s+)?)'([A-Za-z_$][A-Za-z0-9_$]*)'(\s*(?:=.*)?;)$/;

		// tsv's line with the key's one pair of quotes dropped, or `null` for a line that
		// holds no kept field key. The line's VALUE may well spell the key as a string
		// (`'b' = 'b';`), so the caller compares the whole line.
		const unquote_field_key = (o_line: string): { key: string; unquoted: string } | null => {
			const keyword = keyword_field_key.exec(o_line);
			if (keyword && /\b(?:accessor|abstract)\b/.test(keyword[2])) {
				return { key: keyword[3], unquoted: keyword[1] + keyword[3] + keyword[4] };
			}
			const bare = bare_field_key.exec(o_line);
			return bare ? { key: bare[2], unquoted: bare[1] + bare[2] + bare[3] } : null;
		};
		// A KEPT key was written quoted. Necessary, not sufficient — the string may be a
		// value elsewhere in the source — but a source that never spells it rules the
		// claim out: there tsv would have ADDED the quotes.
		const source_spells_string = (key: string): boolean =>
			ctx.source.includes(`'${key}'`) || ctx.source.includes(`"${key}"`);

		// The WHOLE hunk must be this divergence: prettier's changed lines are tsv's, in
		// order, each with one pair of quotes dropped. A hunk that also moves another line
		// — the continuation of a value that wraps under a kept key, an unrelated
		// neighbour — holds a difference this pattern cannot vouch for.
		const hunk_indices = find_matching_hunks(
			ctx.hunks,
			(hunk) =>
				hunk.added_lines.length > 0 &&
				hunk.added_lines.length === hunk.removed_lines.length &&
				hunk.added_lines.every((o_line, i) => {
					const kept = unquote_field_key(o_line);
					return (
						kept !== null &&
						kept.unquoted === hunk.removed_lines[i] &&
						source_spells_string(kept.key)
					);
				})
		);

		if (hunk_indices.length > 0) {
			return {
				pattern: 'field_key_quoted',
				confidence: 'certain',
				hunk_indices,
				reason:
					'Quoted class field key kept (prettier unquotes an auto-accessor or abstract field key, and every field key of a `.js` file or a Svelte template expression)'
			};
		}
		return null;
	}
};

// ─── Pattern Registry ───────────────────────────────────────────────────────
//
// Ordered: specific → broad. Specific patterns run first for best explanations.
// Multiple patterns CAN claim the same hunk (by design).

/**
 * Retained parenthesized union member with an interior line comment: prettier
 * explodes the inner union one member per line (`| a` / `| b // c`), tsv applies
 * its union-fit layout and keeps it inline (`a | b // c`). The line comment forces
 * the parens open in both, so the only difference is the inner union's inline vs
 * exploded layout. Catalogued as **Retained paren union member line comment** in
 * conformance_prettier_ts_comments.md; the same shape is 18389's remaining unexplained hunk.
 *
 * Content-preservation proof: strip prettier's leading `| ` from each exploded
 * member and rejoin with ` | ` — a pure inline↔exploded reflow is byte-identical to
 * ours' inline line, so a dropped or added member (real content loss) breaks the
 * equality and is never claimed. `may_alter_char_frequency` stays false (fail-closed):
 * the reflow only toggles the leading pipes prettier adds, which the SAFETY
 * differential already treats as prettier-excess rather than ours-loss.
 */
const union_paren_member_inline: DivergencePattern = {
	id: 'union_paren_member_inline',
	description:
		'Interior line comment in a retained parenthesized union member: prettier explodes the inner union one-per-line, tsv keeps it inline (union-fit)',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: ['typescript/types/union_intersection_retained_paren_line_comment_prettier_divergence'],
	detect(ctx) {
		const hunk_indices = find_matching_hunks(ctx.hunks, (hunk) => {
			// prettier (removed) explodes: >= 2 leading-pipe union members, nothing else.
			const removed = hunk.removed_lines.map((l) => l.trim());
			if (removed.length < 2) return false;
			if (!removed.every((l) => l.startsWith('| '))) return false;
			// ours (added) collapses to a single inline line.
			const added = hunk.added_lines.map((l) => l.trim());
			if (added.length !== 1) return false;
			// A pure inline<->exploded reflow: strip each exploded member's `| ` and
			// rejoin with ` | `; equality proves no member was dropped or added.
			const prettier_inline = removed.map((l) => l.slice(2)).join(' | ');
			return prettier_inline === added[0];
		});

		if (hunk_indices.length > 0) {
			return {
				pattern: 'union_paren_member_inline',
				confidence: 'likely',
				hunk_indices,
				reason:
					'tsv keeps a parenthesized union member inline (union-fit); prettier explodes it one member per line'
			};
		}
		return null;
	}
};

/**
 * The index of the `}` closing the `{` at `line[open]`, or -1 — string contents skipped,
 * so a brace inside a string literal type does not count.
 */
function matching_brace(line: string, open: number): number {
	let depth = 0;
	let quote: string | null = null;
	for (let i = open; i < line.length; i++) {
		const c = line[i];
		if (quote !== null) {
			if (c === '\\') i++;
			else if (c === quote) quote = null;
		} else if (c === "'" || c === '"' || c === '`') {
			quote = c;
		} else if (c === '{') {
			depth++;
		} else if (c === '}' && --depth === 0) {
			return i;
		}
	}
	return -1;
}

/** The index of the first non-space character at or after `from`. */
function skip_spaces(line: string, from: number): number {
	let i = from;
	while (line[i] === ' ' || line[i] === '\t') i++;
	return i;
}

/**
 * Every whitespace character outside a string literal removed — `strip_all_ws` that
 * keeps the spaces inside `'…'`, `"…"` and `` `…` `` (string CONTENT, which no layout
 * moves). A quote left open at the end reads to the end, which only keeps more.
 */
function strip_ws_outside_strings(s: string): string {
	let out = '';
	let quote: string | null = null;
	for (let i = 0; i < s.length; i++) {
		const c = s[i];
		if (quote !== null) {
			out += c;
			if (c === '\\' && i + 1 < s.length) out += s[++i];
			else if (c === quote) quote = null;
		} else if (c === "'" || c === '"' || c === '`') {
			quote = c;
			out += c;
		} else if (!/\s/.test(c)) {
			out += c;
		}
	}
	return out;
}

/** A member list's content as `strip_ws_outside_strings` reads it, a `;` before `}` aside. */
function strip_member_list(s: string): string {
	return strip_ws_outside_strings(s).replace(/;(?=\})/g, '');
}

/**
 * A hugged sole parameter's name and annotation opener, as ours ends the site's first line —
 * with any block comments the author wrote on the `{` line, which ours keeps there (group 2).
 */
const SOLE_PARAM_TYPE_OPENER = /\(([\w$]+)\??\s*:\s*\{((?:[ \t]*\/\*(?:[^*]|\*(?!\/))*\*\/)*)$/;
/** A hugged sole object-pattern parameter's opener, as ours ends the site's first line. */
const SOLE_PARAM_PATTERN_OPENER = /\(\{$/;

/**
 * Whether the flat prettier line `removed` holds, at the place ours' `opener` line ends,
 * a parenthesized list with exactly ONE parameter: `(name?: { … })`, or for an object
 * pattern `({ … }: { … })`. Read by brace matching from the `{` ours opened — the `(`
 * before it opens the list, the `)` after the annotation closes it, so a second
 * parameter (`(a: { … }, b)`) is never a hug.
 */
function flat_sole_param_at(
	removed: string,
	opener: string,
	is_pattern: boolean,
	brace_comments: string
): boolean {
	const head = opener.trimEnd();
	if (!removed.startsWith(head)) return false;
	let close = matching_brace(removed, head.length - 1 - brace_comments.length);
	if (close === -1) return false;
	if (is_pattern) {
		let i = skip_spaces(removed, close + 1);
		if (removed[i] !== ':') return false;
		i = skip_spaces(removed, i + 1);
		if (removed[i] !== '{') return false;
		close = matching_brace(removed, i);
		if (close === -1) return false;
	}
	return removed[skip_spaces(removed, close + 1)] === ')';
}

/** The first member key of an object-type member line (`role: string;` → `role`). */
function member_key(line: string): string | null {
	return /^\s*([^\s:?(;,<]+)/.exec(line)?.[1] ?? null;
}

const sole_param_object_type_hug: DivergencePattern = {
	id: 'sole_param_object_type_hug',
	description:
		"Hugged sole parameter's object type keeps the author's expansion; prettier collapses it flat",
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: [
		'typescript/declarations/function/sole_param_hug_authored_expansion_prettier_divergence',
		'typescript/expressions/calls/callback_sole_param_block_body_hug_prettier_divergence'
	],
	detect(ctx) {
		// conformance_prettier_ts.md §Hugged sole-parameter object type (◆design_choice):
		// prettier's `printObject` returns a hugged sole parameter's object type without its
		// group, losing the author's `shouldBreak`, so an authored `(a: {⏎…⏎})` collapses to
		// one flat line; tsv keeps the break. Each prettier (removed) line is one site,
		// re-laid by a run of our (added) lines:
		//   1. the run's first line ends `(name: {` (or `({` for an annotated object
		//      pattern) and the prettier line holds that list flat with ONE parameter;
		//   2. the run is the prettier line's content, whitespace outside string literals
		//      and the `;` ours adds before each `}` aside — the content-preservation proof
		//      (no member, comma or separator lost, swapped or invented; no string re-spaced);
		//   3. the SOURCE spells this site expanded: `name: {⏎` (`}: {⏎` for the pattern)
		//      followed by the first member's key, at least as often as ours does. Counted,
		//      because an interface field and a parameter share a name and first key all the
		//      time — tsv expanding a FLAT type would be a tsv bug.
		// Blank lines carry nothing; their counts must merely balance.
		const sites_rewrapped = (hunk: DiffHunk): boolean => {
			const removed = hunk.removed_lines.filter((l) => l.trim() !== '');
			const added = hunk.added_lines.filter((l) => l.trim() !== '');
			if (removed.length === 0) return false;
			if (hunk.removed_lines.length - removed.length !== hunk.added_lines.length - added.length) {
				return false;
			}
			let at = 0;
			for (const flat of removed) {
				const opener = added[at];
				if (opener === undefined) return false;
				const named = SOLE_PARAM_TYPE_OPENER.exec(opener.trimEnd());
				const is_pattern = !named && SOLE_PARAM_PATTERN_OPENER.test(opener.trimEnd());
				if (!named && !is_pattern) return false;
				if (!flat_sole_param_at(flat, opener, is_pattern, named?.[2] ?? '')) return false;

				const target = strip_ws_outside_strings(flat);
				let run = '';
				let end = at;
				while (end < added.length && strip_member_list(run).length < target.length) {
					run += strip_ws_outside_strings(added[end]);
					end++;
				}
				if (strip_member_list(run) !== target) return false;

				const run_lines = added.slice(at, end);
				let site: RegExp;
				if (named) {
					const key = member_key(run_lines[1] ?? '');
					if (key === null) return false;
					// the `{`-line comments, each at whatever spacing the source gave it
					const comments = (named[2].match(/\/\*(?:[^*]|\*(?!\/))*\*\//g) ?? [])
						.map((c) => `[ \\t]*${escape_regex(c)}`)
						.join('');
					site = new RegExp(
						`(?<![\\w$])${escape_regex(named[1])}\\??\\s*:\\s*\\{${comments}[ \\t]*\\r?\\n\\s*${escape_regex(key)}`
					);
				} else {
					const annotation = run_lines.findIndex((l) => l.trim() === '}: {');
					const key = annotation === -1 ? null : member_key(run_lines[annotation + 1] ?? '');
					if (key === null) return false;
					site = new RegExp(`\\}\\s*:\\s*\\{[ \\t]*\\r?\\n\\s*${escape_regex(key)}`);
				}
				// a tsv-invented expansion makes ours spell the site once more than the source
				const sites_in = (text: string) => text.match(new RegExp(site.source, 'g'))?.length ?? 0;
				if (sites_in(ctx.source) < sites_in(ctx.ours)) return false;
				at = end;
			}
			return at === added.length;
		};

		const hunk_indices = find_matching_hunks(ctx.hunks, sites_rewrapped);
		if (hunk_indices.length > 0) {
			return {
				pattern: 'sole_param_object_type_hug',
				confidence: 'certain',
				hunk_indices,
				reason:
					"Hugged sole parameter's object type keeps the authored expansion (prettier drops its group and collapses it)"
			};
		}
		return null;
	}
};

/** The prettier and ours line spans one curried-callee callback occupies. */
interface CurriedRegion {
	prettier: { start: number; end: number };
	ours: { start: number; end: number };
}

/**
 * Prove a curried-callee callback region line for line, from the call's head line —
 * `p0` in prettier's output, `o0` in ours — or return null.
 *
 * Prettier: `head((`, the parameters one per line a level in, `): T => {`, the body at
 * the head's level plus one, then `})` + the statement's tail. Ours: `head(`, the whole
 * signature on ONE line a level in, the body one level deeper than prettier's line for
 * line, then `}` and `)` + the same tail. The signature is the same text whitespace
 * aside; ours holds the width on it; and flat on the head's line it would not fit —
 * the overflow that makes prettier break the parameters at all. A signature too wide for
 * a line of its own breaks in ours too ([`broken_signature_end`]), each of its lines then
 * prettier's one level deeper.
 */
function curried_region(
	p_lines: string[],
	o_lines: string[],
	p0: number,
	o0: number
): CurriedRegion | null {
	const head = p_lines[p0];
	if (!head.endsWith(')((') || o_lines[o0] !== head.slice(0, -1)) return null;
	const indent = leading_ws(head);
	const inner = indent + '\t';

	let sig_end = p0 + 1;
	while (sig_end < p_lines.length && p_lines[sig_end].startsWith(inner)) sig_end++;
	const p_sig = p_lines[sig_end];
	if (sig_end === p0 + 1 || p_sig === undefined) return null;
	if (!p_sig.startsWith(indent + ')') || !/=>\s*\{$/.test(p_sig)) return null;

	let o_sig_end = broken_signature_end(p_lines, o_lines, p0, sig_end, o0, inner);
	if (o_sig_end === null) {
		const o_sig = o_lines[o0 + 1];
		if (o_sig === undefined || leading_ws(o_sig) !== inner || o_sig[inner.length] !== '(')
			return null;
		if (!/=>\s*\{$/.test(o_sig) || visual_width(o_sig) > PRINT_WIDTH) return null;
		if (visual_width(o_lines[o0] + o_sig.trimStart()) <= PRINT_WIDTH) return null;
		o_sig_end = o0 + 1;
	}
	if (
		strip_all_ws(p_lines.slice(p0, sig_end + 1).join('')) !==
		strip_all_ws(o_lines.slice(o0, o_sig_end + 1).join(''))
	) {
		return null;
	}

	let p = sig_end + 1;
	let o = o_sig_end + 1;
	for (;;) {
		const line = p_lines[p];
		if (line === undefined) return null;
		if (line.startsWith(indent + '})')) break;
		if (o_lines[o] !== (line === '' ? '' : '\t' + line)) return null;
		p++;
		o++;
	}
	const tail = p_lines[p].slice(indent.length + 2);
	if (o_lines[o] !== inner + '}' || o_lines[o + 1] !== indent + ')' + tail) return null;
	return { prettier: { start: p0, end: p }, ours: { start: o0, end: o + 1 } };
}

/**
 * The ours line ending a curried-callee callback's signature that ours breaks too, or null:
 * `(` alone a level in, prettier's parameter lines and its `): T => {` line each one level
 * deeper, and the signature flat on its own line over the width — the only reason ours
 * breaks it.
 */
function broken_signature_end(
	p_lines: string[],
	o_lines: string[],
	p0: number,
	sig_end: number,
	o0: number,
	inner: string
): number | null {
	if (o_lines[o0 + 1] !== inner + '(') return null;
	let o = o0 + 2;
	for (let p = p0 + 1; p <= sig_end; p++, o++) {
		if (o_lines[o] !== '\t' + p_lines[p]) return null;
	}
	const params = p_lines.slice(p0 + 1, sig_end).map((l) => l.trim());
	const flat = inner + '(' + params.join(' ') + p_lines[sig_end].trim();
	if (visual_width(flat) <= PRINT_WIDTH) return null;
	return o - 1;
}

const curried_callee_callback_hug: DivergencePattern = {
	id: 'curried_callee_callback_hug',
	description:
		'Callback of a curried callee: tsv breaks the argument out with a one-line signature; prettier keeps it hugged and breaks its parameters',
	languages: ['typescript', 'svelte'],
	conformance_sections: ['TypeScript'],
	fixtures: ['typescript/expressions/calls/curried_callback_signature_long_prettier_divergence'],
	detect(ctx) {
		// conformance_prettier_ts.md §Curried-callee callback signature (◆design_choice):
		// prettier's `isDecoratedFunction` exemption keeps `memoize(1000)((` hugged and
		// breaks the parameters; tsv takes the layout any other callee gets. The whole
		// region is proved line for line ([`curried_region`]) — the body one level deeper
		// and otherwise byte-identical — so the diff's many re-indent hunks inside it are
		// claimed together, and a hunk reaching outside it, or a body that changed, is not.
		const p_lines = ctx.prettier_lines!;
		const o_lines = ctx.ours_lines!;
		const regions: CurriedRegion[] = [];
		for (const hunk of ctx.hunks) {
			if (!hunk.prettier_range || !hunk.ours_range) continue;
			const region = curried_region(
				p_lines,
				o_lines,
				hunk.prettier_range.start,
				hunk.ours_range.start
			);
			if (region) regions.push(region);
		}
		if (regions.length === 0) return null;

		// A hunk is the region's when every non-blank line it changes lies inside it.
		// The diff pairs identical blank lines freely, so a blank may be counted just
		// outside; across a region's hunks the blanks must still balance, so no blank
		// line is gained or lost beside it.
		const inside = (span: { start: number; end: number }, at: number): boolean =>
			at >= span.start && at <= span.end;
		const hunk_indices: number[] = [];
		for (const region of regions) {
			const claimed: DiffHunk[] = [];
			for (const hunk of ctx.hunks) {
				let in_region = false;
				let outside = false;
				hunk.removed_lines.forEach((line, i) => {
					if (line.trim() === '') return;
					if (inside(region.prettier, hunk.prettier_range!.start + i)) in_region = true;
					else outside = true;
				});
				hunk.added_lines.forEach((line, i) => {
					if (line.trim() === '') return;
					if (inside(region.ours, hunk.ours_range!.start + i)) in_region = true;
					else outside = true;
				});
				if (in_region && !outside) claimed.push(hunk);
			}
			const blanks = (lines: string[]): number => lines.filter((l) => l.trim() === '').length;
			const removed_blanks = claimed.reduce((n, h) => n + blanks(h.removed_lines), 0);
			const added_blanks = claimed.reduce((n, h) => n + blanks(h.added_lines), 0);
			if (removed_blanks !== added_blanks) continue;
			for (const hunk of claimed) hunk_indices.push(hunk.index);
		}

		if (hunk_indices.length > 0) {
			return {
				pattern: 'curried_callee_callback_hug',
				confidence: 'certain',
				hunk_indices: [...new Set(hunk_indices)].sort((a, b) => a - b),
				reason:
					"Curried callee's callback breaks out with a one-line signature (prettier hugs it and breaks the parameters)"
			};
		}
		return null;
	}
};

// `(?<![\w-])` and not `\b`: a hyphen is a word boundary, so `\blang=` claims
// `data-lang="pug"` and would let this pattern claim a hunk that is a real bug.
//
// Compiled once rather than per tag, unlike the other built-per-call regexes in this file:
// `foreign_body_line_regions` reaches this per LINE of both sides of every divergent Svelte
// file, where those ask once per file or per hunk.
const LANG_ATTR = /(?<![\w-])lang\s*=\s*(?:"([^"]*)"|'([^']*)')/;
const TYPE_ATTR = /(?<![\w-])type\s*=\s*(?:"([^"]*)"|'([^']*)')/;

/**
 * The narrowed `lang`/`type` value an opening tag names, mirroring
 * `ast::lang_attribute`'s reader rules over raw tag text: `lang` outranks `type`
 * whatever their order, the value is trimmed and `text/`-stripped, and an empty value
 * names nothing (falls through to `type`). Entity-spelled values are not decoded here —
 * a corpus heuristic; such a tag goes unclaimed and its file stays `unknown`.
 */
function tag_lang_value(tag: string): string | null {
	const pick = (attr: RegExp): string | null => {
		const m = attr.exec(tag);
		if (!m) return null;
		const narrowed = (m[1] ?? m[2] ?? '').trim().replace(/^text\//, '');
		return narrowed === '' ? null : narrowed;
	};
	return pick(LANG_ATTR) ?? pick(TYPE_ATTR);
}

/** A frozen-body region as line indices into one side's lines, tag lines included. */
interface ForeignBodyRegion {
	start: number;
	end: number;
}

/**
 * Mirrors `ast::EmbeddedLang::formattable_langs`, per tag. A hand copy: this is a TS
 * harness and cannot call the Rust predicate.
 *
 * ⚠️ The two drift directions are NOT symmetric, so keep this list in step in one direction
 * above all. **Wider than Rust's** (a name here that Rust freezes) is the safe half: no
 * region, the hunk goes unclaimed, and the file lands in `unknown`, which is gated. **Narrower
 * than Rust's** is the one that hides a bug: this file calls a body frozen that tsv has
 * started FORMATTING, the region is claimed, and a real printer bug inside it is filed as a
 * known divergence. That is the direction a future change takes — the day tsv gains an scss
 * parser, `scss` moves into the `style` set here, and a stale copy would blind the detector
 * to the new printer exactly when it is likeliest to be wrong.
 */
const FORMATTABLE_EMBEDDED_LANGS: Record<string, readonly string[]> = {
	script: [
		'ts',
		'typescript',
		'js',
		'javascript',
		'ecmascript',
		'application/javascript',
		'application/ecmascript',
		'module'
	],
	style: ['css'],
	template: ['html']
};

/** The closing tag each frozen-body region scans forward for. */
const EMBEDDED_CLOSING_TAG: Record<string, RegExp> = {
	script: /<\/script\s*>/,
	style: /<\/style\s*>/,
	template: /<\/template\s*>/
};

/**
 * The opening tag each frozen-body region starts at — module-level for the same reason as
 * `LANG_ATTR`: it is asked once per LINE.
 */
const EMBEDDED_OPENING_TAG = /<(script|style|template)\b([^>]*)>/;

/**
 * The line regions of frozen foreign-language bodies: each single-line opening
 * `<script|style|template …>` whose `lang`/`type` names a language tsv does not format at
 * that position (style: `css`; script: `ts`; template: `html`), through its closing tag.
 *
 * Every unrecognized shape FAILS OPEN — no region, so the hunk goes unclaimed and its file
 * lands in `unknown`, which is gated. A tag whose attributes wrap across lines is one such
 * shape; **an opening tag with no closing tag after it is the other**, and it is the one that
 * bites, because the natural spelling of the scan fails CLOSED: run `end` to the last line
 * and the region swallows the rest of the file, so every later hunk is claimed as this
 * pattern at `certain` confidence and a real divergence is filed as known. That is not a
 * hypothetical shape — this regex matches an opening tag wherever it appears, including
 * inside a comment (`<!-- example: <style lang="less"> -->`), inside an attribute value, and
 * on a self-closing `<template lang="pug" />`, none of which have a closing tag and all of
 * which parse. So an unterminated open is dropped rather than clamped.
 */
function foreign_body_line_regions(lines: string[]): ForeignBodyRegion[] {
	const regions: ForeignBodyRegion[] = [];
	for (let i = 0; i < lines.length; i++) {
		const open = EMBEDDED_OPENING_TAG.exec(lines[i]);
		if (!open) continue;
		const kind = open[1];
		const lang = tag_lang_value(open[2]);
		if (lang === null || FORMATTABLE_EMBEDDED_LANGS[kind].includes(lang)) continue;
		const close = EMBEDDED_CLOSING_TAG[kind];
		let end = i;
		while (end < lines.length && !close.test(lines[end].slice(end === i ? open.index : 0))) {
			end++;
		}
		if (end === lines.length) continue;
		regions.push({ start: i, end });
		i = end;
	}
	return regions;
}

const foreign_body_freeze: DivergencePattern = {
	id: 'foreign_body_freeze',
	description:
		'tsv freezes an embedded body whose lang/type names a language it does not format at that position (style: only css; script: the JS/TS family; template: only html); prettier formats scss/less with real parsers, unknown script langs via babel-ts, json/importmap scripts via its JSON parser, and unknown-lang templates as markup',
	languages: ['svelte'],
	conformance_sections: ['Svelte: Foreign-language embedded bodies'],
	fixtures: [
		'svelte/script/foreign_lang_frozen_prettier_divergence',
		'svelte/style/foreign_lang_frozen_prettier_divergence',
		'svelte/elements/style_foreign_lang_nested_prettier_divergence',
		'svelte/elements/template_foreign_lang_unknown_prettier_divergence',
		'svelte/elements/template_lang_trim_prettier_divergence'
	],
	detect(ctx) {
		if (ctx.language !== 'svelte') return null;
		const ours_lines = ctx.ours_lines ?? ctx.ours.split('\n');
		const prettier_lines = ctx.prettier_lines ?? ctx.prettier.split('\n');
		const ours_regions = foreign_body_line_regions(ours_lines);
		const prettier_regions = foreign_body_line_regions(prettier_lines);
		if (ours_regions.length === 0 && prettier_regions.length === 0) return null;

		const inside = (
			range: ForeignBodyRegion | null,
			regions: ForeignBodyRegion[]
		): boolean | null => {
			if (!range) return null;
			return regions.some((r) => range.start >= r.start && range.end <= r.end);
		};
		// A hunk is claimed only when every side it has lines on falls inside a frozen
		// region on that side — a diff outside the frozen bodies is not this pattern's.
		const hunk_indices = find_matching_hunks(ctx.hunks, (h) => {
			const ours_in = inside(h.ours_range, ours_regions);
			const prettier_in = inside(h.prettier_range, prettier_regions);
			if (ours_in === null && prettier_in === null) return false;
			return ours_in !== false && prettier_in !== false;
		});
		if (hunk_indices.length === 0) return null;
		return {
			pattern: 'foreign_body_freeze',
			confidence: 'certain',
			hunk_indices,
			reason: 'foreign-language embedded body: tsv keeps the author bytes, prettier formats it'
		};
	}
};

export const PATTERNS: DivergencePattern[] = [
	// 1. Language-specific narrow patterns (certain or rare)
	bom_strip,
	leading_zwnbsp,
	self_closing_nonvoid,
	attr_value_single_quote,
	empty_statement_removal,

	// 2. CSS-specific patterns
	css_url_opaque,
	css_unit_serialize_case,
	css_atrule_spec_spacing,
	css_atrule_long_wrap,
	css_atrule_stable_quirk,
	css_scss_directive_number,
	css_line_comment_freeze,
	css_selector_divergence,
	css_comment_stable_quirk,

	// Directive-driven suppression — the most specific signal there is (an explicit
	// author directive), so it precedes every layout heuristic. The second is the one
	// spelling BOTH formatters honor, where the divergence is the frozen slice's extent.
	format_ignore_preserved,
	prettier_ignore_frozen_terminator,
	prettier_ignore_trailing_colon_head,

	// Terminator-gap comment placement — keyed on a clause-bodied statement, so it runs
	// ahead of the broad `comment_position`.
	clause_terminator_comment_then_blank,

	// 3. Feature-specific patterns
	template_literal_width,
	template_embedded_verbatim,
	jest_each_table,
	field_key_quoted,
	block_expression_logical,
	block_head_nested_array,
	member_expression_call,
	member_chain_hug_convergence,
	nullable_union_type_argument,
	non_null_paren_base,
	nested_await_callee,
	mixed_logical_tail_glued,
	union_paren_member_inline,
	sole_param_object_type_hug,
	curried_callee_callback_hug,
	forced_continuation_indent,

	// 4. Svelte-specific patterns
	foreign_body_freeze,
	spec_block_elements,
	inline_content_hug,
	inline_sibling_newline_flow,
	inline_content_block_style,
	spaced_tag_travel,
	inline_element_travel,
	svelte_boundary_ws_trim,
	fill_after_inline,
	comment_preserved,
	short_expr_100,

	// 5. Semantic preservation patterns
	single_type_param_comma,
	block_comment_chain,
	jsdoc_type_cast_parens,

	// 6. Broad patterns (run last)
	css_value_wrap,
	fill_101_boundary,
	comment_position
];

/** Pattern lookup by id, for resolving a `DivergenceMatch` back to its declaring pattern. */
const pattern_by_id = new Map(PATTERNS.map((p) => [p.id, p]));

/**
 * Detect which known divergence patterns explain the difference between
 * our formatter output and Prettier's output.
 *
 * Returns hunk-level coverage: which hunks are explained by patterns, which are not.
 *
 * @param ctx - Detection context (source, ours, prettier, diff, hunks, language)
 * @returns Hunk coverage result with classification
 */
export function detect_divergences(ctx: DetectionContext): HunkCoverageResult {
	// Pre-compute cached fields (line arrays, code regions)
	if (!ctx.ours_lines) enrich_detection_context(ctx);

	const matches: DivergenceMatch[] = [];
	const { hunks } = ctx;

	for (const pattern of PATTERNS) {
		if (!pattern.languages.includes(ctx.language)) continue;

		const match = pattern.detect(ctx);
		if (match) {
			matches.push(match);
		}
	}

	// Compute hunk coverage
	const explained_hunks = new Set<number>();
	for (const match of matches) {
		for (const idx of match.hunk_indices) {
			explained_hunks.add(idx);
		}
	}

	const all_hunk_indices = hunks.map((h) => h.index);
	const unexplained_hunks = all_hunk_indices.filter((idx) => !explained_hunks.has(idx));

	let classification: HunkCoverageResult['classification'];
	if (matches.length === 0 || explained_hunks.size === 0) {
		classification = 'none_explained';
	} else if (unexplained_hunks.length === 0) {
		classification = 'all_explained';
	} else {
		classification = 'partial';
	}

	// Hunk-scoped SAFETY vouching. `all_explained` alone is too weak to excuse a
	// character-frequency differential: it is a set-cover over hunk indices, so a pattern
	// covering some unrelated hunk is as load-bearing as the one covering the hunk that
	// actually carried the flagged characters. Score each hunk on its own lines, then
	// require every char-risky one to be claimed by a pattern that has declared it can
	// legitimately change char counts.
	const vouching_hunks = new Set<number>();
	for (const match of matches) {
		const pattern = pattern_by_id.get(match.pattern);
		if (!pattern?.may_alter_char_frequency) continue;
		for (const idx of match.hunk_indices) vouching_hunks.add(idx);
	}
	const char_risky_hunks = hunks
		.filter((h) => hunk_alters_semantic_chars(h.removed_lines.join('\n'), h.added_lines.join('\n')))
		.map((h) => h.index);
	const safety_vouched =
		unexplained_hunks.length === 0 && char_risky_hunks.every((idx) => vouching_hunks.has(idx));

	return {
		hunks,
		matches,
		explained_hunks,
		unexplained_hunks,
		classification,
		safety_vouched,
		char_risky_hunks
	};
}
