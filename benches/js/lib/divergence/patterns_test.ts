/**
 * Synthetic tests for divergence detection patterns.
 *
 * Each pattern gets:
 * - Positive test: minimal synthetic diff that SHOULD trigger the pattern
 * - Negative test: similar-looking diff that should NOT trigger
 *
 * This catches overmatching — patterns incorrectly claiming hunks.
 */

import {
	deepStrictEqual as assertEquals,
	notDeepStrictEqual as assertNotEquals
} from 'node:assert';
import { test } from 'vitest';
import { diff_lines, extract_hunks } from '../diff.ts';
import {
	type DetectionContext,
	type DivergenceMatch,
	detect_divergences,
	enrich_detection_context,
	extract_line_comment_contents,
	PATTERNS,
	visual_width
} from './patterns.ts';
import type { Language } from '../types.ts';

/**
 * Create a DetectionContext from ours/prettier strings.
 * Generates diff and hunks automatically.
 */
function make_context(
	ours: string,
	prettier: string,
	language: Language = 'svelte',
	source: string = prettier // simplification: source ≈ prettier, for a pattern that never reads it
): DetectionContext {
	const diff = diff_lines(prettier, ours);
	const hunks = extract_hunks(diff);
	const ctx: DetectionContext = {
		source,
		ours,
		prettier,
		diff,
		hunks,
		language
	};
	enrich_detection_context(ctx);
	return ctx;
}

/** Run a single pattern's detect() on a context. */
function run_pattern(pattern_id: string, ctx: DetectionContext): DivergenceMatch | null {
	const pattern = PATTERNS.find((p) => p.id === pattern_id);
	if (!pattern) throw new Error(`Unknown pattern: ${pattern_id}`);
	return pattern.detect(ctx);
}

/**
 * Assert that OURS really did emit an over-width line in this context.
 *
 * The shape check every forced-overrun test needs before its verdict means anything: a
 * synthetic whose ours side happens to fit proves nothing about the width guard either
 * way, and silently passes as a negative.
 */
function assert_ours_overruns(ctx: DetectionContext): void {
	assertEquals(
		ctx.hunks.some((h) => h.added_lines.some((l) => visual_width(l) > 100)),
		true
	);
}

// ─── inline_content_block_style: the comment-first arm ───────────

test('inline_content_block_style: positive - comment-first inline content', () => {
	// prettier welds the opening comment to the open tag and the closing comment to the
	// close tag; tsv lays the content out block-style, comment delimiters on their own lines.
	const prettier = '<span><!--\n--><span>a</span><!--\n--></span>';
	const ours = '<span>\n\t<!--\n--><span>a</span><!--\n-->\n</span>';
	const match = run_pattern('inline_content_block_style', make_context(ours, prettier));
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'inline_content_block_style');
});

test('inline_content_block_style: negative - comment on its own line in both outputs', () => {
	// Same delimiters, but prettier never welded them: a plain blank-line change is not the
	// block-style relocation and stays unclaimed for its own detector.
	const prettier = '<div>\n\t<!-- c -->\n\n\t<span>a</span>\n</div>';
	const ours = '<div>\n\t<!-- c -->\n\t<span>a</span>\n</div>';
	assertEquals(run_pattern('inline_content_block_style', make_context(ours, prettier)), null);
});

// ─── template_literal_width ─────────────────────────────────────────────────

test('template_literal_width: positive - }` closing on own line', () => {
	// Prettier keeps ${expr} on one line (> 80 chars), we break to separate lines.
	// The diff has a proper removed/added hunk with prettier's long line visible.
	const padding = 'x'.repeat(70);
	const prettier = `\tconst msg = \`${padding} \${expr}\`;`;
	const ours = `\tconst msg = \`${padding} \${\n\t\texpr\n\t}\`;`;
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = `const msg = \`${padding} \${expr}\`;`;
	const match = run_pattern('template_literal_width', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'template_literal_width');
});

test('template_literal_width: positive - ${ at end of line in ours', () => {
	// We break after ${ (end of line), prettier keeps ${expr} inline.
	// Prettier line must be > 80 chars to confirm width-motivated break.
	const prettier =
		'\t\tconsole.error(\n\t\t\t`message content is "${VALUE}" and the result value got "${fixture.prop}" with extra text`,\n\t\t);';
	const ours =
		'\t\tconsole.error(`message content is "${VALUE}" and the result value got "${\n\t\t\t\tfixture.prop\n\t\t\t}" with extra text`);\n';
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source =
		'console.error(`message content is "${VALUE}" and the result value got "${fixture.prop}" with extra text`);';
	const match = run_pattern('template_literal_width', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'template_literal_width');
});

test('template_literal_width: negative - inline ${ on both sides', () => {
	// Both sides have ${expr} inline (not at end of line) — not a template break divergence
	const prettier = '\t\tconsole.log(`hello ${name}`);\n\t\tconsole.log(`bye ${name}`);';
	const ours = '\t\tconsole.log(`hello ${name}`);\n\t\tconsole.log(`goodbye ${name}`);';
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = 'console.log(`hello ${name}`);';
	const match = run_pattern('template_literal_width', ctx);
	assertEquals(match, null);
});

test('template_literal_width: negative - no ${ in source', () => {
	const prettier = 'const x = someVeryLongVariableName.property.method();';
	const ours = 'const x =\n\tsomeVeryLongVariableName.property.method();';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('template_literal_width', ctx);
	assertEquals(match, null);
});

test('template_literal_width: negative - both sides have ${ breaks', () => {
	const prettier = 'const x = `hello ${\n\tname\n} world`;';
	const ours = 'const x = `hello ${\n\tname\n} world`;';
	const ctx = make_context(ours, prettier, 'typescript');
	// No diff, no hunks
	assertEquals(ctx.hunks.length, 0);
});

test('template_literal_width: positive - atomization divergence (both sides break, different interpolation)', () => {
	// Both sides break at ${} boundaries, but at different interpolations.
	// Prettier atomizes simple expressions (keeps ${indent} inline) and breaks elsewhere.
	// We break the simple expression instead. Key signal: isolated simple expression in
	// our added lines that appears inline as ${expr} in prettier's removed lines.
	const prettier =
		'\t\t\treturn `<span style="--indent: ${indent}ch">${\n\t\t\t\tline ?? \'\'\n\t\t\t}</span>`;';
	const ours =
		'\t\t\treturn `<span style="--indent: ${\n\t\t\t\tindent\n\t\t\t}ch">${line ?? \'\'}</span>`;';
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = 'return `<span style="--indent: ${indent}ch">${line ?? \'\'}</span>`;';
	const match = run_pattern('template_literal_width', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'template_literal_width');
});

test('template_literal_width: positive - atomization divergence (more breaks in ours)', () => {
	// Prettier keeps ${spec.method} inline (atomized), we break it.
	// Both sides end with ${ but ours has an additional break.
	const prettier = '\t\t\treturn `${spec.method}: (${';
	const ours = '\t\t\treturn `${\n\t\t\t\tspec.method\n\t\t\t}: (${';
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = 'return `${spec.method}: (${...';
	const match = run_pattern('template_literal_width', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'template_literal_width');
});

test('template_literal_width: positive - atomization divergence (prettier breaks simple expr, ours keeps inline)', () => {
	// Reverse of the typical atomization case: prettier breaks the simple expression
	// (response.status) while ours keeps it inline and breaks a different expression.
	// From load_data.js: `...value: "${response.status}" type: ${typeof response.status}`
	const prettier =
		'\t\t\t\t\t\t\t`response.status is not a number. value: "${\n\t\t\t\t\t\t\t\tresponse.status\n\t\t\t\t\t\t\t}" type: ${typeof response.status}`,';
	const ours =
		'\t\t\t\t\t\t\t`response.status is not a number. value: "${response.status}" type: ${\n\t\t\t\t\t\t\t\ttypeof response.status\n\t\t\t\t\t\t\t}`,';
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source =
		'`response.status is not a number. value: "${response.status}" type: ${typeof response.status}`,';
	const match = run_pattern('template_literal_width', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'template_literal_width');
});

test('template_literal_width: positive - nested template/array in interpolation breaks', () => {
	// Prettier keeps the nested `${[`…`]}` construct inline past print width; ours
	// breaks the inner array bracket. The end-of-line `${` / `}`` markers never
	// appear — Case 3 (nested-template shape + re-wrap guard) claims it.
	const e = 'e'.repeat(64);
	const prettier = `\t\t\t\t\t\t\t\t\t\t\t\t\te: '\${[\`\${${e}}\`]}',`;
	const ours = `\t\t\t\t\t\t\t\t\t\t\t\t\te: '\${[\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\`\${${e}}\`,\n\t\t\t\t\t\t\t\t\t\t\t\t\t]}',`;
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = `e: '\${[\`\${${e}}\`]}',`;
	const vw = visual_width(prettier);
	assertEquals(vw > 100, true, `Expected prettier line > 100, got ${vw}`);
	const match = run_pattern('template_literal_width', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'template_literal_width');
});

test('template_literal_width: negative - nested template line, ours did NOT re-wrap', () => {
	// A wide nested-template interpolation line, but ours emitted the same long
	// line (a different in-place edit — no legitimate break). The re-wrap guard in
	// Case 3 (more added than removed lines) must reject — claiming would mask a
	// formatting bug purely from prettier's width.
	const e = 'e'.repeat(64);
	const prettier = `\t\t\t\t\t\t\t\t\t\t\t\t\te: '\${[\`\${${e}}\`]}',`;
	const ours = `\t\t\t\t\t\t\t\t\t\t\t\t\tE: '\${[\`\${${e}}\`]}',`;
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = `e: '\${[\`\${${e}}\`]}',`;
	const match = run_pattern('template_literal_width', ctx);
	assertEquals(match, null);
});

test('template_literal_width: negative - both sides break same complex expr', () => {
	// Both sides break at ${} but with complex expressions (not atomizable)
	// — not a template atomization divergence
	const prettier = '\t\tconst x = `${\n\t\t\tfoo() + bar()\n\t\t}`;';
	const ours = '\t\tconst x = `${\n\t\t\tfoo() +\n\t\t\tbar()\n\t\t}`;';
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = 'const x = `${foo() + bar()}`;';
	const match = run_pattern('template_literal_width', ctx);
	assertEquals(match, null);
});

// ─── block_expression_logical ───────────────────────────────────────────────

test('block_expression_logical: positive - && at start of line in ours', () => {
	const prettier = '{#if someCondition && anotherCondition && thirdCondition}content{/if}';
	const ours = '{#if someCondition\n\t&& anotherCondition\n\t&& thirdCondition}content{/if}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('block_expression_logical', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'block_expression_logical');
});

test('block_expression_logical: negative - not svelte', () => {
	const prettier = 'if (someCondition && anotherCondition) {}';
	const ours = 'if (someCondition\n\t&& anotherCondition) {}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('block_expression_logical', ctx);
	assertEquals(match, null);
});

test('block_expression_logical: negative - both sides have operator breaks', () => {
	const prettier = '{#if a\n\t&& b}content{/if}';
	const ours = '{#if a\n\t&& b}content{/if}';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(ctx.hunks.length, 0);
});

// ─── fill_101_boundary ──────────────────────────────────────────────────────

test('fill_101_boundary: positive - prettier > 100 chars, we break', () => {
	// Simulate a 105-char prettier line that we break
	const longLine = '\t' + 'x'.repeat(103); // visual width = 2 + 103 = 105
	const prettier = `before\n${longLine}\nafter`;
	const ours = `before\n\t${'x'.repeat(50)}\n\t${'x'.repeat(53)}\nafter`;
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('fill_101_boundary', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'fill_101_boundary');
});

test('fill_101_boundary: negative - prettier lines under 100 chars', () => {
	const prettier = 'before\n\t' + 'x'.repeat(90) + '\nafter';
	const ours = 'before\n\t' + 'x'.repeat(45) + '\n\t' + 'x'.repeat(45) + '\nafter';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('fill_101_boundary', ctx);
	assertEquals(match, null);
});

test('fill_101_boundary: positive - same line count, different wrapping at print width', () => {
	// Prettier has 105-char line, we rewrap to 3 lines all ≤ 100 chars (same total line count)
	const prettierLine = '\t' + 'x'.repeat(50) + ' ' + 'y'.repeat(52); // visual width = 2 + 50 + 1 + 52 = 105
	const prettier = `before\n${prettierLine}\nyy\nafter`;
	// Same 3 content lines, but we break differently (all ≤ 100)
	const ours = `before\n\t${'x'.repeat(50)}\n\t${'y'.repeat(52)} yy\nafter`;
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('fill_101_boundary', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'fill_101_boundary');
});

test('fill_101_boundary: negative - our lines also exceed 100 chars', () => {
	// Both sides have lines > 100 chars — not a print-width boundary divergence
	const longLine = '\t' + 'x'.repeat(103); // visual width = 105
	const prettier = `before\n${longLine}\nafter`;
	const ours = `before\n${longLine}\n\textra\nafter`;
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('fill_101_boundary', ctx);
	assertEquals(match, null);
});

test('fill_101_boundary: negative - we have fewer lines (not a break)', () => {
	const longLine = '\t' + 'x'.repeat(103);
	const prettier = `before\n${longLine}\n${'x'.repeat(50)}\nafter`;
	// We have FEWER lines, not more - not a break scenario
	const ours = `before\n${longLine}\nafter`;
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('fill_101_boundary', ctx);
	assertEquals(match, null);
});

// ─── spec_block_elements ────────────────────────────────────────────────────

test('spec_block_elements: positive - prettier hugs summary content, we expand', () => {
	const prettier =
		'<summary\n\tdata-attr1="value1"\n\tdata-attr2="value2">{@render fn()}</summary\n>';
	const ours =
		'<summary\n\tdata-attr1="value1"\n\tdata-attr2="value2"\n>\n\t{@render fn()}\n</summary>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('spec_block_elements', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'spec_block_elements');
	assertEquals(match!.confidence, 'certain');
});

test('spec_block_elements: positive - glued sibling after </summary> detaches to its own line', () => {
	// prettier (summary inline in its blockElements-derived model) keeps the glued
	// {@html} on the summary line; tsv (summary block, per the HTML spec's UA rules)
	// gives the following sibling its own line.
	const prettier = '<details>\n\t<summary>{title}</summary>{@html content}\n</details>';
	const ours = '<details>\n\t<summary>{title}</summary>\n\t{@html content}\n</details>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('spec_block_elements', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'spec_block_elements');
});

test('spec_block_elements: negative - not svelte', () => {
	const prettier = '<summary\n\tclass="nav">{@render fn()}</summary\n>';
	const ours = '<summary\n\tclass="nav"\n>\n\t{@render fn()}\n</summary>';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('spec_block_elements', ctx);
	assertEquals(match, null);
});

test('spec_block_elements: negative - not a summary element', () => {
	const prettier = '<div\n\tclass="nav">content</div>';
	const ours = '<div\n\tclass="nav"\n>\n\tcontent\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('spec_block_elements', ctx);
	assertEquals(match, null);
});

// ─── inline_content_hug ─────────────────────────────────────────────────────

test('inline_content_hug: positive - we hug >{, prettier breaks >', () => {
	const prettier = '<span\n\tclass="long"\n>\n\t{content}\n</span>';
	const ours = '<span\n\tclass="long"\n>{content}\n</span>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_hug', ctx);
	assertNotEquals(match, null);
});

test('inline_content_hug: positive - prettier >content on same line, we break ternary', () => {
	const prettier =
		"<small\n\t>no action history{show ? '' : ', showing only write actions'}</small";
	const ours = "<small>no action history{show\n\t? ''\n\t: ', showing only write actions'}</small";
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_hug', ctx);
	assertNotEquals(match, null);
});

test('inline_content_hug: positive - a glued cell pair, prettier opens the second cell at the line end', () => {
	// the corpus shape it still explains: tsv gives the second `<td>` a line of its own with
	// its content inline, prettier leaves `<td>` at the end of the first cell's line
	const prettier =
		'<tr>\n\t<td><code>[k]</code></td><td>\n\t\ttoggle (currently <code>{x}</code>)\n\t</td>\n</tr>';
	const ours =
		'<tr>\n\t<td><code>[k]</code></td>\n\t<td>toggle (currently <code>{x}</code>)</td>\n</tr>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_hug', ctx);
	assertNotEquals(match, null);
});

test('inline_content_hug: negative - not svelte', () => {
	const prettier = '<span\n\tclass="long"\n>\n\t{content}\n</span>';
	const ours = '<span\n\tclass="long"\n>{content}\n</span>';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('inline_content_hug', ctx);
	assertEquals(match, null);
});

// ─── inline_sibling_newline_flow ────────────────────────────────────────────

test('inline_sibling_newline_flow: positive - inline element flowed onto the text line', () => {
	// prettier keeps the authored newline before <strong>; ours respells it as the
	// space it already renders as. Content identical, ours one line shorter.
	const prettier = '<div>\n\tLorem ipsum,\n\t<strong>dolor</strong>.\n</div>';
	const ours = '<div>\n\tLorem ipsum, <strong>dolor</strong>.\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_sibling_newline_flow', ctx);
	assertNotEquals(match, null);
});

test('inline_sibling_newline_flow: negative - not svelte', () => {
	const prettier = '<div>\n\tLorem ipsum,\n\t<strong>dolor</strong>.\n</div>';
	const ours = '<div>\n\tLorem ipsum, <strong>dolor</strong>.\n</div>';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

test('inline_sibling_newline_flow: negative - an EATEN blank line is not a flow', () => {
	// A blank line is an authored separator the rule never crosses. Welding would
	// treat `A⏎⏎B` and `A B` as equal, so without the blank-line guard this real
	// authoring-intent change would be absorbed as a layout claim.
	const prettier = '<div>\n\t<span>a</span>\n\n\t<span>b</span>\n</div>';
	const ours = '<div>\n\t<span>a</span> <span>b</span>\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

test('inline_sibling_newline_flow: negative - GLUE direction (separator eaten)', () => {
	// ours dropped the inter-sibling space entirely rather than respelling it:
	// welds to `<span>a</span> <span>b</span>` vs `<span>a</span><span>b</span>`.
	const prettier = '<div>\n\t<span>a</span>\n\t<span>b</span>\n</div>';
	const ours = '<div>\n\t<span>a</span><span>b</span>\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

test('inline_sibling_newline_flow: negative - ours is the side that BROKE', () => {
	// Directional: the rule only ever collapses lines. A hunk where ours added lines
	// belongs to some other pattern.
	const prettier = '<div>\n\tLorem ipsum, <strong>dolor</strong>.\n</div>';
	const ours = '<div>\n\tLorem ipsum,\n\t<strong>dolor</strong>.\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

test('inline_sibling_newline_flow: negative - dropped content is never claimed', () => {
	// The weld equality is the content-preservation proof: lose a word and it fails.
	const prettier = '<div>\n\tLorem ipsum,\n\t<strong>dolor</strong>.\n</div>';
	const ours = '<div>\n\tLorem, <strong>dolor</strong>.\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

test('inline_sibling_newline_flow: positive - re-pack (equal counts, break moves later)', () => {
	// The flowed run is over-width, so the fill re-breaks at a later boundary: line
	// counts match, ours' first line strictly extends prettier's, all ours lines ≤ 100.
	const pad = 'lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor';
	const prettier = `<li>\n\t<a href={url}>${pad}</a>\n\t— {description} and a tail wide enough to overflow the flowed line\n</li>`;
	const ours = `<li>\n\t<a href={url}>${pad}</a> —\n\t{description} and a tail wide enough to overflow the flowed line\n</li>`;
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_sibling_newline_flow', ctx);
	assertNotEquals(match, null);
});

test('inline_sibling_newline_flow: negative - re-pack refuses ours breaking EARLIER', () => {
	// The mirror shape: ours' first line is a PREFIX of prettier's (the break moved
	// earlier though the packed form fits) — the deep inline-container early-break
	// defect. The extension key must refuse it so it surfaces as partial/unknown.
	const prettier =
		'<span>\n\tdispatch on duplicate names: <code>throw</code> | <code>warn</code>\n\t(default: emit diagnostic)\n</span>';
	const ours =
		'<span>\n\tdispatch on duplicate names: <code>throw</code> |\n\t<code>warn</code> (default: emit diagnostic)\n</span>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

test('inline_sibling_newline_flow: negative - re-pack refuses an over-width ours line', () => {
	// The hard-limit guard: an ours line past 100 is not the sanctioned re-pack, even
	// with the weld equality and the extension key both holding.
	const wide = 'w'.repeat(79);
	const prettier = `<li>\n\t<a href={url}>${wide}</a>\n\t— {description}\n</li>`;
	const ours = `<li>\n\t<a href={url}>${wide}</a> —\n\t{description}\n</li>`;
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

test('inline_sibling_newline_flow: positive - composed with the fragment-edge trim', () => {
	// One hunk carrying BOTH sanctioned respellings at once: the newline before `and`
	// flows onto the content line, and the render-free run inside the <a> is trimmed.
	// Neither rule's own equality holds alone, so without the composed arm the hunk
	// falls through every pattern and the file surfaces as `unknown`.
	const prettier = '<p>\n\t<a href="/chat"> Discord chatroom </a>\n\tand let us know\n</p>';
	const ours = '<p>\n\t<a href="/chat">Discord chatroom</a> and let us know\n</p>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertNotEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

test('inline_sibling_newline_flow: negative - composed arm never absorbs an eaten separator', () => {
	// The composed arm normalizes only FRAGMENT-EDGE runs. The run after `</a>` is
	// inter-sibling — render-significant, so it survives the collapse on both sides —
	// and ours ate it outright. Claiming this would hide real content loss behind a
	// layout claim.
	const prettier = '<p>\n\t<a href="/chat"> Discord </a>\n\tand let us know\n</p>';
	const ours = '<p>\n\t<a href="/chat">Discord</a>and let us know\n</p>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

test('inline_sibling_newline_flow: negative - composed arm is directional on whitespace', () => {
	// The trim only ever REMOVES. Here ours is the side that added the fragment-edge
	// run, so the collapse equality holds but the direction is wrong.
	const prettier = '<p>\n\t<a href="/chat">Discord chatroom</a>\n\tand let us know\n</p>';
	const ours = '<p>\n\t<a href="/chat"> Discord chatroom </a> and let us know\n</p>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('inline_sibling_newline_flow', ctx), null);
});

// ─── inline_content_block_style ─────────────────────────────────────────────

test('inline_content_block_style: positive - ours block-style, prettier dangles closing >', () => {
	// prettier hugs content to the attr line and dangles the closing `>`; ours keeps
	// both tags intact with the content on its own indented line. Whitespace-only.
	const prettier = '<code\n\tclass="x">PUBLIC</code\n>';
	const ours = '<code\n\tclass="x"\n>\n\tPUBLIC\n</code>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertNotEquals(match, null);
});

test('inline_content_block_style: positive - ours dangles the open > to its own line', () => {
	const prettier = '<span class="x">{content}</span>';
	const ours = '<span\n\tclass="x"\n>{content}</span\n>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertNotEquals(match, null);
});

test('inline_content_block_style: negative - not svelte', () => {
	const prettier = '<code\n\tclass="x">PUBLIC</code\n>';
	const ours = '<code\n\tclass="x"\n>\n\tPUBLIC\n</code>';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('inline_content_block_style', ctx);
	assertEquals(match, null);
});

test('inline_content_block_style: negative - format-ignore verbatim (whitespace-only, no tag dangle)', () => {
	// tags stay intact and in place; only redundant internal spaces differ. No
	// dangled delimiter → must NOT be claimed (it is a format-ignore divergence).
	const prettier = '<div class="a">text</div>';
	const ours = '<div    class="a"    >text</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertEquals(match, null);
});

test('inline_content_block_style: negative - empty-destructure brace spacing (no tag dangle)', () => {
	const prettier = '{#each items as { }}<div>x</div>{/each}';
	const ours = '{#each items as {}}<div>x</div>{/each}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertEquals(match, null);
});

test('inline_content_block_style: positive - block body dropped to its own line', () => {
	// prettier hugs the block body onto the head line; tsv drops it, leaving the
	// `{#snippet …}` head alone on its own line. Whitespace-only.
	const prettier = '{#snippet foo()}{#if x}<A />{/if}{/snippet}';
	const ours = '{#snippet foo()}\n\t{#if x}<A />{/if}\n{/snippet}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertNotEquals(match, null);
});

test('inline_content_block_style: positive - snippet declaration takes its own line', () => {
	// The declaration own-line rule: prettier welds a one-lined `{#snippet}` to the
	// content beside it; ours gives the declaration its own line. Whitespace-only.
	const prettier = '<Card href={x}>docs{#snippet icon()}{glyph}{/snippet}</Card>';
	const ours = '<Card href={x}>\n\tdocs\n\t{#snippet icon()}{glyph}{/snippet}\n</Card>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertNotEquals(match, null);
});

test('inline_content_block_style: positive - declaration tag takes its own line', () => {
	// The `{@const}` flavor of the same rule (the compact authoring one-lines it).
	const prettier = '{#if cond}{@const x = 1}{/if}';
	const ours = '{#if cond}\n\t{@const x = 1}\n{/if}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertNotEquals(match, null);
});

test('inline_content_block_style: negative - a render tag alone is not a declaration', () => {
	// `{@render}` produces output, so it is NOT in the own-line declaration set —
	// an isolated render tag carries no signature and must stay unclaimed even
	// though the diff is whitespace-only.
	const prettier = '<div>a{@render f()}b</div>';
	const ours = '<div>\n\ta\n\t{@render f()}\n\tb\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertEquals(match, null);
});

test('inline_content_block_style: negative - block head not isolated (hugged in ours)', () => {
	// A `{#if}` head that stays hugged inside an element on ours side is not a
	// dropped-body signature (no head-alone line, no tag dangle).
	const prettier = '<div>\n\t{#if c}text{/if}\n</div>';
	const ours = '<div>{#if c}text{/if}</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertEquals(match, null);
});

test('inline_content_block_style: negative - content differs (safety gate blocks a real loss)', () => {
	// Same block-style/dangle shape, but the text content itself differs — the
	// whitespace-only gate fails so the detector can never absorb a content change.
	const prettier = '<code\n\tclass="x">GOODBYE</code\n>';
	const ours = '<code\n\tclass="x"\n>\n\tHELLO\n</code>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertEquals(match, null);
});

test('inline_content_block_style: positive - break-before, complete open tag dangles at EOL', () => {
	// The break-before posture (form a): prettier keeps the whole opening tag on the
	// overflowing text line (`…using <MdnLink …>` at EOL) and dangles only the content;
	// tsv breaks before the element so it starts a fresh line and collapses inline.
	// The fuz_ui Redirect/+page.svelte shape. Whitespace-only.
	const prettier = 'text using <MdnLink path="/a/b">\n\ta meta tag\n</MdnLink>';
	const ours = 'text using\n<MdnLink path="/a/b">a meta tag</MdnLink>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertNotEquals(match, null);
});

test('inline_content_block_style: positive - break-before, bare tag name dangles (attrs wrap)', () => {
	// The break-before posture (form b): prettier wraps the void component's attributes,
	// leaving the bare tag NAME dangling after the text (`…with the <TomeLink` at EOL) and
	// `/>` on its own line; tsv breaks before it. The fuz_ui icons/logos shape. Whitespace-only.
	const prettier = 'mounted with the <TomeLink\n\tslug="Svg"\n/>';
	const ours = 'mounted with the\n<TomeLink slug="Svg" />';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertNotEquals(match, null);
});

test('inline_content_block_style: negative - open tag legitimately starts its own line', () => {
	// An opening tag that begins its own line (indent-only before `<`, no preceding
	// text + space) is NOT a break-before dangle — the `\S[ \t]` guard rejects it, so a
	// plain indentation-only reflow of an already-fresh-line element stays unclaimed.
	const prettier = '<div>\n\t<span class="x">text</span>\n</div>';
	const ours = '<div>\n\t\t<span class="x">text</span>\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('inline_content_block_style', ctx);
	assertEquals(match, null);
});

// ─── inline_element_travel ──────────────────────────────────────────────────

test('inline_element_travel: positive - welded unit travels, prettier opens the element at the line end', () => {
	// The fuz_css borders-page shape: `(<code>` is welded, so tsv moves the whole unit to
	// a fresh line intact; prettier keeps `(<code>` at the end of the text line and puts
	// the element's content on a line of its own.
	const prettier =
		'<p>\n' +
		'\tClasses like <code>.border_a_{n}</code> apply the palette variables (<code>\n' +
		'\t\t--palette_a_{n}\n' +
		'\t</code>) to borders.\n' +
		'</p>';
	const ours =
		'<p>\n' +
		'\tClasses like <code>.border_a_{n}</code> apply the palette variables\n' +
		'\t(<code>--palette_a_{n}</code>) to borders.\n' +
		'</p>';
	const match = run_pattern('inline_element_travel', make_context(ours, prettier));
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'inline_element_travel');
});

test('inline_element_travel: positive - attributes broken at the line end', () => {
	const prettier =
		'<p>\n' +
		'\ttext1 text2 and <a\n' +
		'\t\thref="aaaa"\n' +
		'\t>\n' +
		'\t\tcontent\n' +
		'\t</a> tail\n' +
		'</p>';
	const ours = '<p>\n\ttext1 text2 and\n\t<a href="aaaa">content</a>\n\ttail\n</p>';
	assertNotEquals(run_pattern('inline_element_travel', make_context(ours, prettier)), null);
});

test('inline_element_travel: negative - unit glued to the start of the line (no boundary to spend)', () => {
	// The sibling-`>` dangle shape: the element is glued to the text in front of it with
	// no whitespace, so it has nowhere to travel from — a different divergence.
	const prettier = '<p>\n\tffff<span>\n\t\tx\n\t</span>bbbb\n</p>';
	const ours = '<p>\n\tffff<span>x</span\n\t>bbbb\n</p>';
	assertEquals(run_pattern('inline_element_travel', make_context(ours, prettier)), null);
});

test('inline_element_travel: negative - a content change is not a reflow', () => {
	const prettier = '<p>\n\ttext1 text2 (<code>\n\t\tx\n\t</code>) tail\n</p>';
	const ours = '<p>\n\ttext1 text2\n\t(<code>y</code>) tail\n</p>';
	assertEquals(run_pattern('inline_element_travel', make_context(ours, prettier)), null);
});

test('inline_element_travel: negative - not svelte', () => {
	const prettier = '<p>\n\ttext1 text2 (<code>\n\t\tx\n\t</code>) tail\n</p>';
	const ours = '<p>\n\ttext1 text2\n\t(<code>x</code>) tail\n</p>';
	assertEquals(
		run_pattern('inline_element_travel', make_context(ours, prettier, 'typescript')),
		null
	);
});

// ─── spaced_tag_travel ──────────────────────────────────────────────────────

test('spaced_tag_travel: positive - traveled tag breaks internally on its fresh line', () => {
	// The zzz CapabilityWebsocket shape: ours travels the wide spaced tag to a fresh
	// line and breaks it internally there (the expression cannot fit flat anywhere);
	// prettier keeps it on the text line and opens it mid-line.
	const tail =
		"\t\t? 'connected connected connected connected connected connected'\n" +
		"\t\t: 'disconnected disconnected disconnected disconnected disconnected'}\n" +
		'</span>';
	const prettier = '<span>\n\twebsocket websocket websocket websocket {socket.connected\n' + tail;
	const ours = '<span>\n\twebsocket websocket websocket websocket\n\t{socket.connected\n' + tail;
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('spaced_tag_travel', ctx);
	assertNotEquals(match, null);
});

test('spaced_tag_travel: positive - traveled tag collapses flat, prettier breaks in parens', () => {
	// The tsv.fuz.dev BenchmarksConformance shape: ours travels the second tag and
	// collapses it flat; prettier opens it mid-line and breaks inside the call parens.
	// Exercises the expression-aware weld (a break after `(` / before `)` joins with
	// no space).
	const indent = '\t\t\t\t\t\t\t';
	const prettier =
		'<td>\n' +
		indent +
		"{row.files_processed.toLocaleString('en-US')} / {row.files_total.toLocaleString(\n" +
		indent +
		"\t'en-US'\n" +
		indent +
		')}\n' +
		'</td>';
	const ours =
		'<td>\n' +
		indent +
		"{row.files_processed.toLocaleString('en-US')} /\n" +
		indent +
		"{row.files_total.toLocaleString('en-US')}\n" +
		'</td>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('spaced_tag_travel', ctx);
	assertNotEquals(match, null);
});

test('spaced_tag_travel: negative - not svelte', () => {
	const prettier = '<span>\n\taaaa bbbb {cond\n\t\t? 1\n\t\t: 2}\n</span>';
	const ours = '<span>\n\taaaa bbbb\n\t{cond ? 1 : 2}\n</span>';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(run_pattern('spaced_tag_travel', ctx), null);
});

test('spaced_tag_travel: negative - GLUED mid-line open on the prettier side', () => {
	// The zzz ThreadListitem shape: prettier's unmatched `{` is glued to a word
	// (`token{thread.token_count !==`) — the welded word+tag pair's territory, not the
	// spaced rule's — and ours' own side tears a tag that FITS flat. Claiming this
	// would mask a live formatter defect.
	const prettier =
		'<small>\n' +
		"\t{turn_count} message{turn_count !== 1 ? 's' : ''}, {thread.token_count} token{thread.token_count !==\n" +
		'\t1\n' +
		"\t\t? 's'\n" +
		"\t\t: ''}\n" +
		'</small>';
	const ours =
		'<small>\n' +
		'\t{turn_count} message{turn_count !== 1\n' +
		"\t\t? 's'\n" +
		"\t\t: ''}, {thread.token_count} token{thread.token_count !== 1 ? 's' : ''}\n" +
		'</small>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('spaced_tag_travel', ctx), null);
});

test('spaced_tag_travel: negative - ours tears open a tag that fits flat', () => {
	// Prettier carries the spaced mid-line marker, but ours' own side has an
	// unmatched `{` whose flat spelling fits easily at its indent — an avoidable
	// tear (the zzz DiskfileMetrics defect class), never a sanctioned travel.
	const words =
		'aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll mmmm nnnn oooo pppp qqqq rrrr ssss';
	const prettier = `<p>\n\t${words} {cond\n\t\t? 'a'\n\t\t: 'b'} tail\n</p>`;
	const ours = `<p>\n\t${words}\n\t{cond\n\t\t? 'a'\n\t\t: 'b'} tail\n</p>`;
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('spaced_tag_travel', ctx), null);
});

test('spaced_tag_travel: negative - prettier keeps a compact balanced form', () => {
	// The zzz DiskfileMetrics hunk: prettier's side is the compact form (every `{`
	// closed on its line — no mid-line-open marker), ours tears two tags open.
	// No prettier marker → unclaimed, so the defect surfaces as unknown.
	const prettier =
		'<div>\n' + "\t{a > 0 ? '+' : ''}{diff} =\n" + "\t{a > 0 ? '+' : ''}{pct}%\n" + '</div>';
	const ours =
		'<div>\n' +
		'\t{a > 0\n' +
		"\t\t? '+'\n" +
		"\t\t: ''}{diff} = {a > 0\n" +
		"\t\t? '+'\n" +
		"\t\t: ''}{pct}%\n" +
		'</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('spaced_tag_travel', ctx), null);
});

test('spaced_tag_travel: negative - dropped content is never claimed', () => {
	// The weld equality is the content-preservation proof: lose a word and it fails.
	const prettier =
		'<span>\n\twebsocket aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii {socket.connected\n\t\t? 1\n\t\t: 2}\n</span>';
	const ours =
		'<span>\n\taaaa bbbb cccc dddd eeee ffff gggg hhhh iiii\n\t{socket.connected ? 1 : 2}\n</span>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('spaced_tag_travel', ctx), null);
});

test('spaced_tag_travel: negative - short respelling with no width motive', () => {
	// Prettier mid-line marker + clean weld, but the flat content fits well under
	// print width — travel never fires there, so this is some other reflow.
	const prettier = '<span>\n\taa {cond\n\t\t? 1\n\t\t: 2}\n</span>';
	const ours = '<span>\n\taa\n\t{cond ? 1 : 2}\n</span>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('spaced_tag_travel', ctx), null);
});

// ─── svelte_boundary_ws_trim ────────────────────────────────────────────────

test('svelte_boundary_ws_trim: positive - fragment-edge run trimmed inside a tag', () => {
	// The legitimate class: whitespace at a tag's content boundary is render-free
	// (Svelte 5 clean_nodes deletes every fragment-edge run at compile), so tsv
	// trims it where prettier keeps the boundary space.
	const prettier = '<span> text </span>';
	const ours = '<span>text</span>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertNotEquals(match, null);
});

test('svelte_boundary_ws_trim: positive - block-section boundary runs trimmed', () => {
	// Each block branch is its own fragment, so the runs after `{#if x}` and
	// before `{/if}` are fragment edges — render-free, legitimately trimmed.
	const prettier = '{#if x} <span>a</span> {/if}';
	const ours = '{#if x}<span>a</span>{/if}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertNotEquals(match, null);
});

test('svelte_boundary_ws_trim: positive - boundary trim on a tag with an arrow-handler attr', () => {
	// The open-tag matcher must tolerate `>` inside a braced attr expression —
	// `onclick={() => …}` is ubiquitous in Svelte — or a real fragment-edge trim
	// on such an element reads unknown (regressed live on fuz_ui's Teleport page).
	const prettier =
		'<button type="button" onclick={() => (swap = !swap)}> teleport the bunny </button>';
	const ours = '<button type="button" onclick={() => (swap = !swap)}>teleport the bunny</button>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertNotEquals(match, null);
});

test('svelte_boundary_ws_trim: positive - boundary trim on a tag with a quoted `>` attr', () => {
	const prettier = '<span title="a > b"> x </span>';
	const ours = '<span title="a > b">x</span>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertNotEquals(match, null);
});

test('svelte_boundary_ws_trim: negative - ours ADDS boundary whitespace (some other reflow)', () => {
	// The trim only removes; a diff where ours carries more whitespace is some
	// other reflow and must stay unclaimed (the count_ws direction guard).
	const prettier = '<span>text</span>';
	const ours = '<span> text </span>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertEquals(match, null);
});

test('svelte_boundary_ws_trim: negative - inter-sibling space between elements deleted (render-changing)', () => {
	// NOT the trim class: whitespace BETWEEN sibling nodes is render-significant
	// (Svelte collapses it to one space — it never vanishes). Ours deleting it
	// renders "a b" as "ab"; claiming this hunk would bucket a real rendering
	// bug as a sanctioned divergence.
	const prettier = '<p><span>a</span> <span>b</span></p>';
	const ours = '<p><span>a</span><span>b</span></p>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertEquals(match, null);
});

test('svelte_boundary_ws_trim: negative - inter-sibling space between expression tags deleted (render-changing)', () => {
	// `{a} {b}` renders with a space; `{a}{b}` without. Same render-significant
	// inter-sibling class as adjacent elements — must not be claimed.
	const prettier = '<p>{a} {b}</p>';
	const ours = '<p>{a}{b}</p>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertEquals(match, null);
});

test('svelte_boundary_ws_trim: negative - space between text and inline element deleted (render-changing)', () => {
	// "hi <b>x</b>" renders "hi x"; gluing renders "hix". The run sits between
	// sibling nodes (text, element) — render-significant, must not be claimed.
	const prettier = '<p>hi <b>x</b></p>';
	const ours = '<p>hi<b>x</b></p>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertEquals(match, null);
});

test('svelte_boundary_ws_trim: positive - identical script present, template trim still claimed', () => {
	// A verbatim <script> region must not defeat the equality when its content is
	// byte-identical on both sides — the trim claim rides on the template alone.
	const prettier = '<script>\n\tlet x = 1;\n</script>\n\n<span> text </span>';
	const ours = '<script>\n\tlet x = 1;\n</script>\n\n<span>text</span>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertNotEquals(match, null);
});

test('svelte_boundary_ws_trim: negative - ws deleted inside a script template-literal string', () => {
	// `a <b> c` → `a <b>c` inside a template literal is STRING content — program
	// bytes, not template markup. Tag-shaped, so the fragment-edge erasure would
	// equate the two sides if it ran over script text; SAFETY counts no whitespace,
	// so a claim here would hide real content loss. Script interiors stay verbatim.
	const prettier = '<script>\n\tconst s = `a <b> c`;\n</script>';
	const ours = '<script>\n\tconst s = `a <b>c`;\n</script>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertEquals(match, null);
});

test('svelte_boundary_ws_trim: negative - ws deleted inside a style content string', () => {
	// The CSS analog: `content: 'a <b> c'` → `'a <b>c'` is string bytes.
	const prettier = "<style>\n\tp::before {\n\t\tcontent: 'a <b> c';\n\t}\n</style>";
	const ours = "<style>\n\tp::before {\n\t\tcontent: 'a <b>c';\n\t}\n</style>";
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('svelte_boundary_ws_trim', ctx);
	assertEquals(match, null);
});

test('svelte_boundary_ws_trim: negative - script-string deletion not claimed alongside a template trim', () => {
	// Mixed file: the template trim hunk may be claimed, but the hunk inside the
	// <script> region must not be — its whitespace is program bytes.
	const prettier =
		'<script>\n\tconst s = `a <b> c`;\n</script>\n\n<div>\n\t<span> ok </span>\n</div>';
	const ours = '<script>\n\tconst s = `a <b>c`;\n</script>\n\n<div>\n\t<span>ok</span>\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const coverage = detect_divergences(ctx);
	assertNotEquals(coverage.classification, 'all_explained');
});

test('svelte_boundary_ws_trim: negative - mixed file must not blanket-claim the render-changing hunk', () => {
	// One legitimate fragment-edge trim plus one render-changing inter-sibling
	// deletion. The legit trim may be claimed, but the deletion's hunk must not
	// be — a blanket claim would classify the file all_explained and hide the bug.
	const prettier = '<div>\n\t<span> a </span>\n\t<p><i>x</i> <i>y</i></p>\n</div>';
	const ours = '<div>\n\t<span>a</span>\n\t<p><i>x</i><i>y</i></p>\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const coverage = detect_divergences(ctx);
	assertNotEquals(coverage.classification, 'all_explained');
});

// ─── self_closing_nonvoid ───────────────────────────────────────────────────

test('self_closing_nonvoid: positive - self-closing component', () => {
	const prettier = '<Component></Component>';
	const ours = '<Component />';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('self_closing_nonvoid', ctx);
	assertNotEquals(match, null);
});

test('self_closing_nonvoid: negative - not svelte', () => {
	const prettier = '<Component></Component>';
	const ours = '<Component />';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('self_closing_nonvoid', ctx);
	assertEquals(match, null);
});

test('self_closing_nonvoid: positive - HTML element ours expands self-closing', () => {
	const prettier = '<div />';
	const ours = '<div></div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('self_closing_nonvoid', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'self_closing_nonvoid');
});

test('self_closing_nonvoid: positive - split hunks from identical intervening line', () => {
	// When <div /> → <div></div> has an identical <div></div> between them,
	// the diff splits into two hunks (one remove-only, one add-only)
	const prettier = '<div />\n<div></div>';
	const ours = '<div></div>\n<div></div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('self_closing_nonvoid', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.hunk_indices.length, 2);
});

test('self_closing_nonvoid: positive - multiline element /> vs ></div>', () => {
	const prettier = '  data-my-prop\n/>';
	const ours = '  data-my-prop\n></div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('self_closing_nonvoid', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'self_closing_nonvoid');
});

test('self_closing_nonvoid: negative - different elements in wrapping diff', () => {
	// Self-closing <Glyph /> is same in both outputs (just rewrapped),
	// </ProviderLink> is an unrelated close tag also rewrapped
	const prettier = '><span><Glyph glyph={GLYPH} /> text</span\n> provider</ProviderLink';
	const ours = '><span><Glyph glyph={GLYPH} /> text</span> provider</ProviderLink';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('self_closing_nonvoid', ctx);
	assertEquals(match, null);
});

test('self_closing_nonvoid: negative - dotted component name regex escape', () => {
	// <X.Y /> (member expression component) self-closes in ours,
	// </X_Y> is a different component's close tag in prettier.
	// Without escaping `.` in the regex, `X.Y` matches `X_Y`
	// because `.` is a regex wildcard — false positive.
	const prettier = '</X_Y>';
	const ours = '<X.Y />';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('self_closing_nonvoid', ctx);
	assertEquals(match, null);
});

// ─── bom_strip ──────────────────────────────────────────────────────────────

test('bom_strip: positive - BOM in source, we strip', () => {
	const prettier = '\ufeffconst x = 1;';
	const ours = 'const x = 1;';
	const ctx = make_context(ours, prettier, 'typescript');
	// BOM needs to be in source
	ctx.source = '\ufeffconst x = 1;';
	const match = run_pattern('bom_strip', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.confidence, 'certain');
});

test('bom_strip: negative - no BOM in source', () => {
	const prettier = 'const x = 1;';
	const ours = 'const y = 1;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('bom_strip', ctx);
	assertEquals(match, null);
});

// ─── leading_zwnbsp ─────────────────────────────────────────────────────────

const B = '\ufeff';

/** The four corpus readings the two fixtures give: source → [ours, prettier]. */
const LEADING_ZWNBSP_CASES: Array<[string, Language, string, string, string]> = [
	['css input', 'css', `${B}${B}a {\n}\n`, `${B}${B}a {\n}\n`, `${B}a {\n}\n`],
	['css authored behind a space', 'css', ` ${B}a{}\n`, `${B}${B}a {\n}\n`, `${B}a {\n}\n`],
	[
		'svelte input',
		'svelte',
		`${B}${B}\n<div></div>\n`,
		`${B}${B}\n<div></div>\n`,
		`${B}<div></div>\n`
	],
	[
		'svelte authored behind a space',
		'svelte',
		` ${B}<div></div>\n`,
		`${B}${B}\n<div></div>\n`,
		`<div></div>\n`
	]
];

for (const [label, language, source, ours, prettier] of LEADING_ZWNBSP_CASES) {
	test(`leading_zwnbsp: positive - ${label}: every hunk claimed, the SAFETY delta vouched`, () => {
		const ctx = make_context(ours, prettier, language, source);
		const coverage = detect_divergences(ctx);
		assertEquals(coverage.classification, 'all_explained');
		assertEquals(coverage.safety_vouched, true);
		assertEquals(
			coverage.matches.map((m) => m.pattern),
			['leading_zwnbsp']
		);
	});
}

test('leading_zwnbsp: positive - the one content U+FEFF behind a leading newline, as tsv writes it', () => {
	// the ASCII-whitespace allowance the space witness needs holds a newline the same way
	for (const [language, source, ours, prettier] of [
		['css', `\n${B}a{}\n`, `${B}${B}a {\n}\n`, `${B}a {\n}\n`],
		['svelte', `\n${B}<div></div>\n`, `${B}${B}\n<div></div>\n`, `<div></div>\n`]
	] as const) {
		const ctx = make_context(ours, prettier, language, source);
		assertEquals(run_pattern('leading_zwnbsp', ctx)?.pattern, 'leading_zwnbsp', language);
	}
});

test('leading_zwnbsp: positive - a U+FEFF inside the content, which both keep', () => {
	const ctx = make_context(
		`${B}${B}a {\n\tcontent: "${B}";\n}\n`,
		`${B}a {\n\tcontent: "${B}";\n}\n`,
		'css',
		`${B}${B}a { content: "${B}"; }\n`
	);
	assertEquals(run_pattern('leading_zwnbsp', ctx)?.pattern, 'leading_zwnbsp');
});

test('leading_zwnbsp: negative - anything past the U+FEFF differing, or a U+FEFF the source never held', () => {
	const near_misses: Array<[string, Language, string, string, string]> = [
		// a rule tsv lost past the U+FEFF: the rest must be prettier's, byte for byte
		[
			'content lost past it',
			'css',
			`${B}${B}a {}\nb {}\n`,
			`${B}${B}a {\n}\n`,
			`${B}a {\n}\n\nb {\n}\n`
		],
		// a U+FEFF the source holds after content, not ahead of it: not this divergence
		['the source U+FEFF after content', 'css', `a${B} {}\n`, `${B}${B}a {\n}\n`, `${B}a {\n}\n`],
		// a BOM alone in the source: tsv writing a content U+FEFF there would be fabrication
		['a BOM alone in the source', 'css', `${B}a {}\n`, `${B}${B}a {\n}\n`, `${B}a {\n}\n`],
		// prettier kept the U+FEFF too: whatever differs, it is not this
		['prettier keeping it', 'css', `${B}${B}a{}\n`, `${B}${B}a {\n}\n`, `${B}${B}a {}\n`],
		// two content U+FEFFs, of which prettier keeps one: the rest past each side's lead
		// agrees, but prettier dropped nothing this pattern is about
		[
			'prettier keeping one of two',
			'css',
			`${B}${B}${B}a {}\n`,
			`${B}${B}${B}a {\n}\n`,
			`${B}${B}a {\n}\n`
		],
		// tsv lost a content U+FEFF: ours past its BOM must hold every one the source holds
		// past its own, wherever the source puts them
		[
			'one of two content U+FEFFs dropped',
			'css',
			`${B}${B}${B}a {}\n`,
			`${B}${B}a {\n}\n`,
			`${B}a {\n}\n`
		],
		[
			'two of three content U+FEFFs dropped',
			'css',
			`${B}${B}${B}${B}a {}\n`,
			`${B}${B}a {\n}\n`,
			`${B}a {\n}\n`
		],
		[
			'the second content U+FEFF, behind a newline, dropped',
			'css',
			`${B}${B}\n${B}a {}\n`,
			`${B}${B}a {\n}\n`,
			`${B}a {\n}\n`
		],
		[
			'the second content U+FEFF, behind a newline, dropped (svelte)',
			'svelte',
			`${B}${B}\n${B}<div></div>\n`,
			`${B}${B}\n<div></div>\n`,
			`${B}<div></div>\n`
		],
		// a second content U+FEFF behind a character that isn't ASCII whitespace, which both
		// formatters drop with it: the rest agrees, but tsv lost it
		...(['\u00a0', '\u2028', '\u200b'] as const).map(
			(between): [string, Language, string, string, string] => [
				`the second content U+FEFF behind U+${between.codePointAt(0)!.toString(16).toUpperCase().padStart(4, '0')}, dropped`,
				'css',
				`${B}${B}${between}${B}a {}\n`,
				`${B}${B}a {\n}\n`,
				`${B}a {\n}\n`
			]
		),
		[
			'the second content U+FEFF behind an NBSP, dropped (svelte)',
			'svelte',
			`${B}${B}\u00a0${B}<div></div>\n`,
			`${B}${B}\n<div></div>\n`,
			`${B}<div></div>\n`
		],
		// a U+FEFF past the content, which both formatters drop: tsv lost it all the same
		['a trailing U+FEFF dropped', 'css', `${B}${B}a {}\n${B}`, `${B}${B}a {\n}\n`, `${B}a {\n}\n`],
		[
			'a U+FEFF inside the content dropped',
			'css',
			`${B}${B}a { content: "${B}"; }\n`,
			`${B}${B}a {\n\tcontent: "";\n}\n`,
			`${B}a {\n\tcontent: "";\n}\n`
		],
		// ours writing a U+FEFF the source never held, past the one it keeps
		[
			'a U+FEFF ours wrote past it',
			'css',
			`${B}${B}a {}\n`,
			`${B}${B}a {\n}\n${B}`,
			`${B}a {\n}\n${B}`
		],
		// the source's pair kept, but off the start: not where this pattern looks
		['the pair moved off the start', 'css', `${B}${B}a {}\n`, `a {\n}\n${B}${B}`, `${B}a {\n}\n`],
		// the reverse: prettier keeps the content U+FEFF and ours drops it
		['the reverse direction', 'css', `${B}${B}a {}\n`, `${B}a {\n}\n`, `${B}${B}a {\n}\n`],
		// ours without the load-bearing BOM
		['ours without the BOM', 'css', `${B}${B}a {}\n`, `${B}a {\n}\n`, `a {\n}\n`],
		// the own-line allowance is Svelte's: a CSS U+FEFF never stands on a line alone
		[
			'a CSS U+FEFF on a line of its own',
			'css',
			`${B}${B}a {}\n`,
			`${B}${B}\na {\n}\n`,
			`${B}a {\n}\n`
		],
		// a Svelte text node changed past the U+FEFF's line
		[
			'svelte content past its line',
			'svelte',
			`${B}${B}\n<div>x</div>\n`,
			`${B}${B}\n<div></div>\n`,
			`${B}<div>x</div>\n`
		],
		// whitespace JS counts but ASCII doesn't, ahead of the U+FEFF: an NBSP is content
		[
			'an NBSP ahead of it',
			'svelte',
			`\u00a0${B}<div></div>\n`,
			`${B}${B}\n<div></div>\n`,
			`<div></div>\n`
		]
	];
	for (const [label, language, source, ours, prettier] of near_misses) {
		const ctx = make_context(ours, prettier, language, source);
		assertEquals(run_pattern('leading_zwnbsp', ctx), null, label);
	}
});

test('leading_zwnbsp: TypeScript is no case of it — U+FEFF is ECMAScript whitespace', () => {
	const ctx = make_context(
		`${B}${B}const a = 1;\n`,
		`${B}const a = 1;\n`,
		'typescript',
		`${B}${B}const a = 1;\n`
	);
	assertEquals(
		detect_divergences(ctx).matches.some((m) => m.pattern === 'leading_zwnbsp'),
		false
	);
});

// ─── fill_after_inline ──────────────────────────────────────────────────────

test('fill_after_inline: positive - long line with inline close tag', () => {
	// 70 chars of content puts prettier's packed line at 128 and OURS at 98 — the shape the
	// divergence actually takes. A content run wide enough to leave ours over the limit too
	// would be a formatter defect, and the ours-side width guard rejects it (below).
	const longContent = 'x'.repeat(70);
	const prettier = `\t<p>Some text <span>${longContent}</span> more text after the inline</p>`;
	const ours = `\t<p>Some text <span>${longContent}</span>\n\tmore text after the inline</p>`;
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(visual_width(ours.split('\n')[0]) <= 100, true);
	const match = run_pattern('fill_after_inline', ctx);
	assertNotEquals(match, null);
});

test('fill_after_inline: negative - ours re-wrapped but its own line still overruns', () => {
	// Same shape at 90 chars of content: ours breaks the trailing text off and STILL emits a
	// 118-column line with a fill seam in it (` <span>`). Re-wrapping is not the claim — the
	// claim is that ours spent the breaks it had, and this one did not.
	const longContent = 'x'.repeat(90);
	const prettier = `\t<p>Some text <span>${longContent}</span> more text after the inline</p>`;
	const ours = `\t<p>Some text <span>${longContent}</span>\n\tmore text after the inline</p>`;
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(visual_width(ours.split('\n')[0]) > 100, true);
	assertEquals(run_pattern('fill_after_inline', ctx), null);
});

test('fill_after_inline: negative - inline close tag under 100 chars', () => {
	const prettier = '\t<p>Some text <span>short</span> more text</p>';
	const ours = '\t<p>Some text <span>short</span>\n\tmore text</p>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('fill_after_inline', ctx);
	assertEquals(match, null);
});

test('fill_after_inline: negative - not svelte', () => {
	const longContent = 'x'.repeat(90);
	const prettier = `\t<p>Some text <span>${longContent}</span> more text</p>`;
	const ours = `\t<p>Some text <span>${longContent}</span>\n\tmore text</p>`;
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('fill_after_inline', ctx);
	assertEquals(match, null);
});

// ─── css_value_wrap ─────────────────────────────────────────────────────────

test('css_value_wrap: positive - long CSS property value', () => {
	const longValue = 'var(--a) ' + 'color-mix(in srgb, red, blue) '.repeat(3);
	const prettier = `\tbox-shadow: ${longValue};`;
	const ours = `\tbox-shadow:\n\t\t${longValue.split(' ').slice(0, 3).join(' ')}\n\t\t${longValue
		.split(' ')
		.slice(3)
		.join(' ')};`;
	const ctx = make_context(ours, prettier, 'css');
	const match = run_pattern('css_value_wrap', ctx);
	assertNotEquals(match, null);
});

test('css_value_wrap: negative - short CSS property value', () => {
	const prettier = '\tcolor: red;';
	const ours = '\tcolor: blue;';
	const ctx = make_context(ours, prettier, 'css');
	const match = run_pattern('css_value_wrap', ctx);
	assertEquals(match, null);
});

test('css_value_wrap: positive - the over-width ours line is one component value', () => {
	// The forced-overrun licence in CSS. `prettier/tests/format/css/parens/parens.css` is this
	// shape: the IE `filter` value is a SINGLE function, so its only whitespace sits inside the
	// parens where no formatter breaks, and the declaration stands at 112 columns. Ours broke
	// the sibling declaration it could break; the strict "every ours line <= 100" reading filed
	// the whole file unexplained.
	const atom = `progid:DXImageTransform.Microsoft.gradient(${'startColorstr=#fffffff, '.repeat(4)}x=1)`;
	const prettier = `.bar {\n\tfilter: ${atom} ${atom};\n}`;
	const ours = `.bar {\n\tfilter: ${atom}\n\t\t${atom};\n}`;
	const ctx = make_context(ours, prettier, 'css');
	assert_ours_overruns(ctx);
	assertNotEquals(run_pattern('css_value_wrap', ctx), null);
});

test('css_value_wrap: negative - the over-width ours line still has a top-level seam', () => {
	// The over-match rejection for the licence above: same widths, but each ours line carries a
	// depth-0 space between two component values — a seam the space-separated list wrap would
	// have taken. Only a value with NO top-level separator is an atom.
	const half = `url(${'a'.repeat(88)}) center`;
	const prettier = `.bar {\n\tbackground: ${half} ${half};\n}`;
	const ours = `.bar {\n\tbackground: ${half}\n\t\t${half};\n}`;
	const ctx = make_context(ours, prettier, 'css');
	assert_ours_overruns(ctx);
	assertEquals(run_pattern('css_value_wrap', ctx), null);
});

test('css_value_wrap: negative - a top-level COMMA is a seam too', () => {
	// The comma half of the same rule — the comma-separated list wrap. A depth-0 comma with no
	// space after it (which prettier's own `parens.css` spells) must still read as a seam.
	const half = `${'a'.repeat(52)},${'b'.repeat(52)}`;
	const prettier = `.bar {\n\tgrid-template-areas: ${half} ${half};\n}`;
	const ours = `.bar {\n\tgrid-template-areas: ${half}\n\t\t${half};\n}`;
	const ctx = make_context(ours, prettier, 'css');
	assert_ours_overruns(ctx);
	assertEquals(run_pattern('css_value_wrap', ctx), null);
});

// ─── member_expression_call ─────────────────────────────────────────────────

test('member_expression_call: positive - require.resolve.paths (path_calls_long)', () => {
	// The fixture `path_calls_long_prettier_divergence`'s `require.resolve.paths` site:
	// prettier breaks at the chain, tsv expands the argument; the tokens are the same.
	const prettier =
		"\tconst d = require.resolve\n\t\t.paths('./aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa');\n";
	const ours =
		"\tconst d = require.resolve.paths(\n\t\t'./aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'\n\t);\n";
	assert_claims_every_hunk(make_context(ours, prettier, 'typescript'), 'member_expression_call');
});

test('member_expression_call: negative - no module pattern in source', () => {
	const prettier = 'const p = something.other("path");';
	const ours = 'const p = something.other(\n\t"path",\n);';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('member_expression_call', ctx);
	assertEquals(match, null);
});

// ─── union_paren_member_inline ──────────────────────────────────────────────

test('union_paren_member_inline: positive - inner union kept inline vs exploded', () => {
	// prettier explodes `| a` / `| b // c`; tsv keeps `a | b // c` inline (18389's shape).
	const prettier = '\t| (\n\t\t\t| A\n\t\t\t| B // comment 1\n\t  )\n\t| C;';
	const ours = '\t| (\n\t\t\tA | B // comment 1\n\t  )\n\t| C;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('union_paren_member_inline', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'union_paren_member_inline');
});

test('union_paren_member_inline: negative - overmatch rejection, a member is DROPPED', () => {
	// prettier has three members; ours drops `C`. A pure reflow would preserve every
	// member — the string-equality proof fails, so a content-loss bug is never claimed.
	const prettier = '\t| (\n\t\t\t| A\n\t\t\t| B\n\t\t\t| C // c\n\t  )\n\t| D;';
	const ours = '\t| (\n\t\t\tA | B // c\n\t  )\n\t| D;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('union_paren_member_inline', ctx);
	assertEquals(match, null);
});

test('union_paren_member_inline: negative - overmatch rejection, a member is ADDED', () => {
	// ours has an extra member `C` prettier does not — also a content change, rejected.
	const prettier = '\t| (\n\t\t\t| A\n\t\t\t| B // c\n\t  )\n\t| D;';
	const ours = '\t| (\n\t\t\tA | B | C // c\n\t  )\n\t| D;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('union_paren_member_inline', ctx);
	assertEquals(match, null);
});

// ─── comment_position ───────────────────────────────────────────────────────

test('comment_position: positive - comment moved to different line', () => {
	// Prettier puts comment after {, we put it on its own line
	// The comment text "todo" is the same, just on different lines
	const prettier = 'for (let i = 0; i < n; i++) // todo\n{\n\tx++;\n}';
	const ours = 'for (let i = 0; i < n; i++)\n\t// todo\n{\n\tx++;\n}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertNotEquals(match, null);
});

test('comment_position: positive - prettier MERGED two trailing line comments', () => {
	// The canonical shape of this divergence family: prettier relocates both
	// comments onto one line, where the second `//` becomes mere TEXT of the
	// first (an information-losing merge); tsv preserves position and
	// continuation-indents. Read as a single comment the merged side is named
	// `c1 // c2`, which overlaps neither of ours — so this went unclaimed while
	// its single-comment sibling was claimed.
	const prettier = 'const b = 2; // c1 // c2';
	const ours = 'const b // c1\n\t= 2; // c2';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertNotEquals(match, null);
});

test('comment_position: negative - a URL in a comment is not split at `//`', () => {
	// `http://x` must stay ONE comment text. Splitting it would invent the texts
	// `see http:` and `x`, either of which could spuriously overlap a real
	// comment elsewhere — so the split skips a `//` preceded by `:`.
	assertEquals(extract_line_comment_contents('a; // see http://x'), ['see http://x']);
	assertEquals(extract_line_comment_contents('a; // c1 // c2'), ['c1', 'c2']);
	// no line comment at all — caller falls back to the block-comment extractor
	assertEquals(extract_line_comment_contents('a; /* b */'), []);
});

test('comment_position: negative - merged comments do NOT excuse a code change', () => {
	// The split widens only the TEXT-overlap gate; the non-comment content
	// checks still have to pass. Here the code genuinely differs (a call gained
	// an argument), so the hunk stays unclaimed despite the comment overlap.
	const prettier = 'f(a); // c1 // c2';
	const ours = 'f(a, EXTRA_ARGUMENT_ADDED, AND_ANOTHER_ONE_HERE) // c1\n\t; // c2';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertEquals(match, null);
});

test('comment_position: negative - identical comments same position', () => {
	const prettier = 'const x = 1; // comment\nconst y = 2;';
	const ours = 'const x = 1; // comment\nconst y = 2;';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(ctx.hunks.length, 0);
});

test('comment_position: negative - comment incidental to code layout change', () => {
	// Non-comment code differs (return vs return + paren wrapping) — comment is incidental
	const prettier = 'return (\n\tstr\n\t\t// replace\n\t\t.replace(/a/g, "-")\n);';
	const ours = 'return str\n\t// replace\n\t.replace(/a/g, "-");';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertEquals(match, null);
});

test('comment_position: negative - Case 1 comment not in other side output', () => {
	// Comment on one side only, and the comment text doesn't exist in the other output
	const prettier = 'const x = 1;\nconst y = 2;';
	const ours = 'const x = 1;\n// added comment\nconst y = 2;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertEquals(match, null);
});

test('comment_position: positive - Case 1 comment moved out of hunk region', () => {
	// Comment on one side of hunk, but text exists in other side's full output (moved)
	const prettier = '// todo\nconst x = 1;\nconst y = 2;';
	const ours = 'const x = 1;\n// todo\nconst y = 2;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertNotEquals(match, null);
});

test('comment_position: positive - comment absorbed into block body', () => {
	// Prettier absorbs comment between ) and {} into the block body, reformatting the block
	const prettier = 'while (a) {\n\t/* comment */\n}';
	const ours = 'while (a) /* comment */ {}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertNotEquals(match, null);
});

test('comment_position: positive - line comment absorbed into try block', () => {
	// Prettier absorbs line comment between try and { into block body
	const prettier = 'try {\n\t// comment\n} catch (e) {}';
	const ours = 'try // comment\n{\n} catch (e) {}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertNotEquals(match, null);
});

test('comment_position: positive - comment absorbed into catch parens', () => {
	// Prettier absorbs line comment after catch (e) into parens, reformatting to multiline
	const prettier = '} catch (\n\te // comment\n) {}';
	const ours = '} catch (e) // comment\n{}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertNotEquals(match, null);
});

test('comment_position: positive - Case 3 structural relocation around bordering comment', () => {
	// Empty-switch shape: the `// note` comment is byte-identical in both outputs,
	// so the diff aligns it as a CONTEXT line; the hunk carries only the
	// discriminant-paren reshape (`switch (x) {` ↔ `switch (\n\tx\n) {`). The
	// comment borders the hunk in BOTH outputs and exists in both → Case 3 claims.
	const prettier = '\tswitch (\n\t\tx\n\t\t// note\n\t) {\n\t}';
	const ours = '\tswitch (x) {\n\t\t// note\n\t}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'comment_position');
});

test('comment_position: negative - Case 3 bordering comment DROPPED by prettier', () => {
	// Same structural reshape, but prettier DROPPED the `// note` comment entirely
	// (a content loss). The "exists as a whole comment line in BOTH outputs" guard
	// must reject — claiming would mask the drop as a known divergence and, in
	// corpus_compare_format, downgrade a real SAFETY data-loss to `known`.
	const prettier = '\tswitch (\n\t\tx\n\t) {\n\t}';
	const ours = '\tswitch (x) {\n\t\t// note\n\t}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertEquals(match, null);
});

test('comment_position: negative - Case 3 bordering comment CHANGED, not relocated', () => {
	// The comment bordering the hunk differs between the two outputs (`// note` vs
	// `// other`) — the comment text was altered, not merely repositioned. The
	// border-text-must-match-in-both guard must reject.
	const prettier = '\tswitch (\n\t\tx\n\t\t// other\n\t) {\n\t}';
	const ours = '\tswitch (x) {\n\t\t// note\n\t}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertEquals(match, null);
});

test('comment_position: negative - Case 3 preserved comment not bordering the hunk', () => {
	// A preserved comment exists in both outputs but is NOT the immediate border of
	// the structural hunk (a blank line and other code separate them). Case 3 must
	// not claim a structural reshape just because some preserved comment lives
	// elsewhere in the file.
	const prettier = '\t// faraway\n\tconst z = 1;\n\n\tswitch (\n\t\tx\n\t) {\n\t}';
	const ours = '\t// faraway\n\tconst z = 1;\n\n\tswitch (x) {\n\t}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertEquals(match, null);
});

// ─── short_expr_100 ─────────────────────────────────────────────────────────

test('short_expr_100: positive - block expr slightly over 100', () => {
	// Create a block expression that's 105 chars in prettier (within 100-110 range)
	const expr = 'a'.repeat(65);
	const prettier = `{#if typeof ${expr} === 'string'}content{/if}`;
	const ours = `{#if\n\ttypeof ${expr} === 'string'\n}content{/if}`;
	const ctx = make_context(ours, prettier, 'svelte');
	const vw = visual_width(prettier);
	assertEquals(vw > 100 && vw <= 110, true, `Expected visual width 101-110, got ${vw}`);
	const match = run_pattern('short_expr_100', ctx);
	assertNotEquals(match, null);
});

test('short_expr_100: negative - not svelte', () => {
	const prettier = '{#if typeof x === "string"}content{/if}';
	const ours = '{#if\n\ttypeof x === "string"\n}content{/if}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('short_expr_100', ctx);
	assertEquals(match, null);
});

// ─── block_head_nested_array ────────────────────────────────────────────────

test('block_head_nested_array: positive - arrays, objects, and an array one level in', () => {
	for (const [prettier, ours] of [
		['{#each [[0, 0], [6, 0]] as [a, b]}', '{#each [\n\t[0, 0],\n\t[6, 0]\n] as [a, b]}'],
		[
			'{:else if [{ a: 1, b: 2 }, { a: 3, b: 4 }]}',
			'{:else if [\n\t{ a: 1, b: 2 },\n\t{ a: 3, b: 4 }\n]}'
		],
		['{#key [[[0, 0], [6, 0]]]}', '{#key [\n\t[\n\t\t[0, 0],\n\t\t[6, 0]\n\t]\n]}'],
		[
			'\t{#if [[0, 0], [6, 0]] === [[a, b], [c, d]]}',
			'\t{#if [\n\t\t[0, 0],\n\t\t[6, 0]\n\t] === [\n\t\t[a, b],\n\t\t[c, d]\n\t]}'
		],
		['{#if [[0, 0], [6, 0]] /* c */ && b}', '{#if [\n\t[0, 0],\n\t[6, 0]\n] /* c */ && b}'],
		[
			'<pre>{#each [[0, 0], [6, 0]] as x}x{/each}</pre>',
			'<pre>{#each [\n\t[0, 0],\n\t[6, 0]\n] as x}x{/each}</pre>'
		],
		[
			"{#if [[0, 0], [6, 0]]}<p>don't  a b</p>{/if}",
			"{#if [\n\t[0, 0],\n\t[6, 0]\n]}<p>don't  a b</p>{/if}"
		]
	]) {
		const ctx = make_context(ours, prettier, 'svelte');
		assertNotEquals(run_pattern('block_head_nested_array', ctx), null, prettier);
	}
});

test('block_head_nested_array: negative - an element lost, or its content changed', () => {
	const prettier = '{#each [[0, 0], [6, 0], [7, 0]] as [a, b]}';
	for (const ours of [
		'{#each [\n\t[0, 0],\n\t[6, 0]\n] as [a, b]}',
		'{#each [\n\t[0, 0],\n\t[6, 1],\n\t[7, 0]\n] as [a, b]}'
	]) {
		const ctx = make_context(ours, prettier, 'svelte');
		assertEquals(run_pattern('block_head_nested_array', ctx), null, ours);
	}
});

test("block_head_nested_array: negative - the clause or closer off the array's last line", () => {
	for (const [prettier, ours] of [
		['{#each [[0, 0], [6, 0]] as x}', '{#each [\n\t[0, 0],\n\t[6, 0]\n]\nas x}'],
		['{#if [[0, 0], [6, 0]]}', '{#if [\n\t[0, 0],\n\t[6, 0]\n]\n}'],
		['{#if fn([[0, 0], [6, 0]], a)}', '{#if fn(\n\t[\n\t\t[0, 0],\n\t\t[6, 0]\n\t],\n\ta\n)}']
	]) {
		const ctx = make_context(ours, prettier, 'svelte');
		assertEquals(run_pattern('block_head_nested_array', ctx), null, ours);
	}
});

test('block_head_nested_array: negative - an element off its indent, or a blank line', () => {
	const prettier = '{#each [[0, 0], [6, 0]] as x}';
	for (const ours of [
		'{#each [\n\t\t\t[0, 0],\n\t\t\t[6, 0]\n\t] as x}',
		'{#each [\n\t[0, 0],\n\t\t\t[6, 0]\n] as x}',
		'{#each [\n\t[0, 0],\n\t[6, 0]\n\n\n] as x}',
		'{#each [\n\t[0, 0],\n\n\t[6, 0]\n] as x}'
	]) {
		const ctx = make_context(ours, prettier, 'svelte');
		assertEquals(run_pattern('block_head_nested_array', ctx), null, ours);
	}
});

test('block_head_nested_array: negative - whitespace changed beside the array or in it', () => {
	for (const [prettier, ours] of [
		[
			'{#if [[0, 0], [6, 0]]}<p>a b</p>{/if}',
			'{#if [\n\t[0, 0],\n\t[6, 0]\n]}\n\t<p>ab</p>\n{/if}'
		],
		['{#if [[0, 0], [6, 0]]}<p>a b</p>{/if}', '{#if [\n\t[0, 0],\n\t[6, 0]\n]}<p>ab</p>{/if}'],
		['a b {#if [[0, 0], [6, 0]]}x{/if}', 'a b{#if [\n\t[0, 0],\n\t[6, 0]\n]}x{/if}'],
		['<b>a</b>{#if [[0, 0], [6, 0]]}x{/if}', '<b>a</b> {#if [\n\t[0, 0],\n\t[6, 0]\n]}x{/if}'],
		['{#if [[/a b/, 0], [6, 0]]}', '{#if [\n\t[/ab/, 0],\n\t[6, 0]\n]}']
	]) {
		const ctx = make_context(ours, prettier, 'svelte');
		assertEquals(run_pattern('block_head_nested_array', ctx), null, ours);
	}
});

test('block_head_nested_array: negative - an array that stays flat', () => {
	for (const [prettier, ours] of [
		['{#each [[0], [6]] as x}', '{#each [\n\t[0],\n\t[6]\n] as x}'],
		["{#each [['a, b'], ['c, d']] as x}", "{#each [\n\t['a, b'],\n\t['c, d']\n] as x}"],
		['{#each [[0, 0], [6]] as x}', '{#each [\n\t[0, 0],\n\t[6]\n] as x}'],
		['{#each [[0, 0], { a: 1, b: 2 }] as x}', '{#each [\n\t[0, 0],\n\t{ a: 1, b: 2 }\n] as x}'],
		['{#each [[0, 0]] as x}', '{#each [\n\t[0, 0]\n] as x}']
	]) {
		const ctx = make_context(ours, prettier, 'svelte');
		assertEquals(run_pattern('block_head_nested_array', ctx), null, ours);
	}
});

test('block_head_nested_array: negative - scalar elements, and an array outside a head', () => {
	const scalars = make_context('{#each [\n\ta,\n\tb\n] as x}', '{#each [a, b] as x}', 'svelte');
	assertEquals(run_pattern('block_head_nested_array', scalars), null);
	const tag = make_context('{[\n\t[0, 0],\n\t[6, 0]\n]}', '{[[0, 0], [6, 0]]}', 'svelte');
	assertEquals(run_pattern('block_head_nested_array', tag), null);
	const behind = make_context(
		'{#if a}{[\n\t[0, 0],\n\t[6, 0]\n]}{/if}',
		'{#if a}{[[0, 0], [6, 0]]}{/if}',
		'svelte'
	);
	assertEquals(run_pattern('block_head_nested_array', behind), null);
});

// ─── css_unit_serialize_case ────────────────────────────────────────────────

test('css_unit_serialize_case: positive - Hz/kHz/Q lowercased in .css', () => {
	const prettier = 'a {\n\tpitch: 440Hz;\n\tpitch: 1kHz;\n\tleft: 10Q;\n}';
	const ours = 'a {\n\tpitch: 440hz;\n\tpitch: 1khz;\n\tleft: 10q;\n}';
	const ctx = make_context(ours, prettier, 'css');
	const match = run_pattern('css_unit_serialize_case', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.confidence, 'certain');
});

test('css_unit_serialize_case: positive - inside a Svelte <style> block', () => {
	const prettier = '<style>\n\ta {\n\t\tpitch: 440Hz;\n\t}\n</style>';
	const ours = '<style>\n\ta {\n\t\tpitch: 440hz;\n\t}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_unit_serialize_case', ctx);
	assertNotEquals(match, null);
});

test('css_unit_serialize_case: negative - reverse direction (ours upcases) is NOT matched', () => {
	// A hypothetical bug where OURS upcases must not be excused — the pattern is
	// direction-specific (prettier-upcases / ours-lowercases only).
	const prettier = 'a {\n\tpitch: 440hz;\n}';
	const ours = 'a {\n\tpitch: 440Hz;\n}';
	const ctx = make_context(ours, prettier, 'css');
	const match = run_pattern('css_unit_serialize_case', ctx);
	assertEquals(match, null);
});

test('css_unit_serialize_case: negative - unrelated value change', () => {
	const prettier = 'a {\n\tcolor: red;\n}';
	const ours = 'a {\n\tcolor: blue;\n}';
	const ctx = make_context(ours, prettier, 'css');
	const match = run_pattern('css_unit_serialize_case', ctx);
	assertEquals(match, null);
});

// ─── css_atrule_spec_spacing ────────────────────────────────────────────────

test('css_atrule_spec_spacing: positive - missing space after and(', () => {
	const prettier =
		'<style>\n@container (min-width: 700px) and(min-height: 500px) {\n\tdiv { color: red; }\n}\n</style>';
	const ours =
		'<style>\n@container (min-width: 700px) and (min-height: 500px) {\n\tdiv { color: red; }\n}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_atrule_spec_spacing', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.confidence, 'certain');
});

test('css_atrule_spec_spacing: negative - correct spacing already', () => {
	const prettier =
		'<style>\n@media screen and (min-width: 768px) {\n\tdiv { color: red; }\n}\n</style>';
	const ours =
		'<style>\n@media screen and (min-width: 768px) {\n\tdiv { color: blue; }\n}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_atrule_spec_spacing', ctx);
	assertEquals(match, null);
});

// ─── css_atrule_long_wrap ───────────────────────────────────────────────────

test('css_atrule_long_wrap: positive - @media over 100 chars, we wrap', () => {
	const longQuery =
		'@media screen and (min-width: 768px) and (max-width: 1024px) and (orientation: landscape) and (color)';
	const prettier = `<style>\n${longQuery} {\n\tdiv { color: red; }\n}\n</style>`;
	const ours = `<style>\n@media screen and (min-width: 768px) and (max-width: 1024px)\n\tand (orientation: landscape) and (color) {\n\tdiv { color: red; }\n}\n</style>`;
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_atrule_long_wrap', ctx);
	assertNotEquals(match, null);
});

test('css_atrule_long_wrap: negative - @media under 100 chars', () => {
	const prettier =
		'<style>\n@media screen and (min-width: 768px) {\n\tdiv { color: red; }\n}\n</style>';
	const ours =
		'<style>\n@media screen\n\tand (min-width: 768px) {\n\tdiv { color: red; }\n}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_atrule_long_wrap', ctx);
	assertEquals(match, null);
});

// ─── css_atrule_stable_quirk ────────────────────────────────────────────────

test('css_atrule_stable_quirk: positive - @layer with extra spaces', () => {
	const prettier = '<style>\n@layer base,  components;\n</style>';
	const ours = '<style>\n@layer base, components;\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_atrule_stable_quirk', ctx);
	assertNotEquals(match, null);
});

test('css_atrule_stable_quirk: positive - @scope with spaces in parens', () => {
	const prettier =
		'<style>\n@scope ( .class1 )  to  ( .class2 ) {\n\timg { border: 1px; }\n}\n</style>';
	const ours = '<style>\n@scope (.class1) to (.class2) {\n\timg { border: 1px; }\n}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_atrule_stable_quirk', ctx);
	assertNotEquals(match, null);
});

test('css_atrule_stable_quirk: negative - at-rule wrapping (different pattern)', () => {
	const prettier =
		'<style>\n@media screen and (min-width: 768px) {\n\tdiv { color: red; }\n}\n</style>';
	const ours =
		'<style>\n@media screen\n\tand (min-width: 768px) {\n\tdiv { color: red; }\n}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_atrule_stable_quirk', ctx);
	assertEquals(match, null);
});

// ─── css_selector_divergence ────────────────────────────────────────────────

test('css_selector_divergence: positive - column combinator ||', () => {
	const prettier = '<style>\ncol.selected||td {\n\tcolor: red;\n}\n</style>';
	const ours = '<style>\ncol.selected || td {\n\tcolor: red;\n}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_selector_divergence', ctx);
	assertNotEquals(match, null);
});

test('css_selector_divergence: positive - nth-child normalization', () => {
	const prettier = '<style>\nli:nth-child(3n- 2) {\n\tcolor: yellow;\n}\n</style>';
	const ours = '<style>\nli:nth-child(3n - 2) {\n\tcolor: yellow;\n}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_selector_divergence', ctx);
	assertNotEquals(match, null);
});

test('css_selector_divergence: negative - || in TypeScript (logical OR)', () => {
	const prettier = 'const x = a || b;';
	const ours = 'const x = a ||\n\tb;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('css_selector_divergence', ctx);
	assertEquals(match, null);
});

test('css_selector_divergence: positive - nested pseudo-args re-indent (:is in :where)', () => {
	// prettier indents the :is() arg list one extra level (`nodes.length > 2`); tsv
	// keys on a real combinator, so the same list sits one tab shallower. Pure re-indent.
	const prettier =
		':where(\n\t:is(\n\t\t\tp,\n\t\t\tul\n\t\t):not(:last-child)\n) {\n\tmargin: 0;\n}';
	const ours = ':where(\n\t:is(\n\t\tp,\n\t\tul\n\t):not(:last-child)\n) {\n\tmargin: 0;\n}';
	const ctx = make_context(ours, prettier, 'css');
	const match = run_pattern('css_selector_divergence', ctx);
	assertNotEquals(match, null);
});

test('css_selector_divergence: negative - selector content actually differs (not pure re-indent)', () => {
	// Same shape, but a selector token changed (`ul` → `ol`): NOT a pure re-indent,
	// so the pseudo-args clause must not claim it (a real content difference).
	const prettier =
		':where(\n\t:is(\n\t\t\tp,\n\t\t\tul\n\t):not(:last-child)\n) {\n\tmargin: 0;\n}';
	const ours = ':where(\n\t:is(\n\t\tp,\n\t\tol\n\t):not(:last-child)\n) {\n\tmargin: 0;\n}';
	const ctx = make_context(ours, prettier, 'css');
	const match = run_pattern('css_selector_divergence', ctx);
	assertEquals(match, null);
});

// ─── forced_continuation_indent ─────────────────────────────────────────────

test('forced_continuation_indent: positive - type after colon line comment indents one level', () => {
	const prettier = 'const e: // c\nFoo = x;';
	const ours = 'const e: // c\n\tFoo = x;';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: positive - module header gap (import keyword→source)', () => {
	const prettier = "import // c\n'a';";
	const ours = "import // c\n\t'a';";
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: positive - prefix type operator operand hang', () => {
	const prettier = 'type A = keyof // c\nB;';
	const ours = 'type A = keyof // c\n\tB;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: positive - key→colon gap (continuation leads with `:`)', () => {
	const prettier = 'interface A {\n\t[\n\t\tkey // c\n\t\t: string\n\t]: number;\n}';
	const ours = 'interface A {\n\t[\n\t\tkey // c\n\t\t\t: string\n\t]: number;\n}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: positive - block comment sits in the target→colon gap', () => {
	// `/* */` never runs to end-of-line, so it cannot force the break — it only
	// separates the annotation target from its colon, which still carries the `//`.
	const prettier = 'type T = {\n\t[k: string] /* x */ : // c\n\tnumber;\n};';
	const ours = 'type T = {\n\t[k: string] /* x */ : // c\n\t\tnumber;\n};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: positive - declaration header gap (keyword→name)', () => {
	const prettier = 'function // c\nf1() {}';
	const ours = 'function // c\n\tf1() {}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: positive - generator `*` sits between keyword and comment', () => {
	const prettier = 'function* // c\ng1() {}';
	const ours = 'function* // c\n\tg1() {}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: positive - Svelte prefixed head, closer dropped to its own line', () => {
	// tsv drops a braced head's closer once the content indents, so the hunk has one
	// more added line than removed — still whitespace-only, so `fold_dropped_closer`
	// restores the shape the re-indent test measures.
	const prettier = '{@html // c\nexpr}';
	const ours = '{@html // c\n\texpr\n}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: positive - unprefixed `{` head line carries the separator', () => {
	// The head line itself changes here (tsv separates the brace from the comment), so
	// the hunk opens ON the head and `split_leading_head` supplies it — including at
	// line 0, where there is no line above the hunk to read one from.
	const prettier = '{// c\na}';
	const ours = '{ // c\n\ta\n}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: negative - a line-leading `{ //` in TYPESCRIPT is a block statement', () => {
	// The bare-brace clause is language-gated: with the space allowed, `{ // c` is a
	// shape the TS printer can produce (a block statement), so only markup may claim it.
	const prettier = '{// c\na;\n}';
	const ours = '{ // c\n\ta;\n}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

test('forced_continuation_indent: negative - an extra added line that is not a closer', () => {
	// The fold is what keeps the whitespace-only safety argument: only a closers-only
	// trailing line may be folded back, never a line carrying content.
	const prettier = '{@html // c\nexpr}';
	const ours = '{@html // c\n\texpr\n\tmore}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

test('forced_continuation_indent: negative - body-open-brace comment is a different gap', () => {
	// The keyword must IMMEDIATELY precede the comment. Here the comment trails the
	// body's `{`, so it never split a keyword from its name — claiming it would let
	// the clause absorb any re-indent under any function.
	const prettier = 'function f() { // c\nbar;\n}';
	const ours = 'function f() { // c\n\tbar;\n}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

test('forced_continuation_indent: negative - prettier RELOCATES the keyword-gap comment', () => {
	// The anonymous class/function expression shape (`expr_anon_line_comment`): the
	// head matches the clause's regex, but prettier moves the comment into the body
	// rather than merely flattening the indent, so `is_pure_reindent` must reject it.
	// That relocation is `comment_position`'s to claim, not this pattern's.
	const prettier = 'const a = class {\n\t// c1\n};';
	const ours = 'const a = class // c1\n{};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

test('forced_continuation_indent: negative - contextual keyword is not a declaration head', () => {
	// The clause's keyword set is closed to the RESERVED words. With the name on the
	// next line `interface` is not a declaration keyword at all — Svelte's parser and
	// prettier both reject this input — so no such divergence exists to explain, and
	// a clause claiming one would be keying on a construct that cannot occur.
	const prettier = 'interface // c\nX {}';
	const ours = 'interface // c\n\tX {}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

test('forced_continuation_indent: negative - ternary branch (line-leading colon)', () => {
	// A `:` at the start of its line is a ternary branch, not an annotation target;
	// requiring a word/closer before the colon excludes it.
	const prettier = 'const x = cond\n\t? a\n\t: // c\nb;';
	const ours = 'const x = cond\n\t? a\n\t: // c\n\t\tb;';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

test('forced_continuation_indent: negative - pure re-indent with no comment above it', () => {
	// The bug-class guard. An indentation defect with no comment in play (a wrong
	// conditional-type body indent is the real precedent) must stay `unknown` — this
	// detector exists to explain COMMENT-forced continuations, and claiming a bare
	// re-indent would mask exactly the tsv defect class it most resembles.
	const prettier = 'foo(\n\tbar\n);';
	const ours = 'foo(\n\t\tbar\n);';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

test('forced_continuation_indent: negative - our continuation is two levels below the head', () => {
	// The rule indents "one level" below the construct head. A deeper continuation
	// is some other layout difference and must not ride along.
	const prettier = "import // c\n'a';";
	const ours = "import // c\n\t\t'a';";
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

test('forced_continuation_indent: positive - multi-line continuation shifts as a block', () => {
	// An intersection hangs its members a further level in, so the continuation is
	// multi-line with internal structure. tsv re-roots the whole block one level
	// below the head; a rule demanding every line sit AT head+1 would reject the
	// case the pattern exists for (real corpus files hold it).
	const prettier = 'elements: // c\n[string] &\n\t[string, B] &\n\t[string, B, C];';
	const ours = 'elements: // c\n\t[string] &\n\t\t[string, B] &\n\t\t[string, B, C];';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: positive - depth is judged against the head, not prettier', () => {
	// Prettier's own line is the DIVERGENCE, so it cannot also be the baseline. Here
	// prettier emits a tab-plus-stray-space and ours sits exactly one level below the
	// `export` head — the rule is satisfied, whatever prettier chose.
	const prettier = 'export // c\n {};';
	const ours = 'export // c\n\t{};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertNotEquals(match, null);
});

test('forced_continuation_indent: negative - own-line comment above an unrelated re-indent', () => {
	// An own-line comment is not evidence that a comment forced the continuation:
	// where one genuinely does lead a continuation, prettier relocates the comment
	// and the hunk stops being a pure re-indent (so `comment_position` claims it).
	// A bare comment sitting above some other re-indent must not be claimed here.
	const prettier = 'const a = 1;\n// c\nfoo(\n\tbar\n);';
	const ours = 'const a = 1;\n// c\nfoo(\n\t\tbar\n);';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

test('forced_continuation_indent: negative - content changed, not a pure re-indent', () => {
	// `is_pure_reindent` is the content-preservation proof the whole detector rests
	// on: a token differing beyond leading whitespace must fail it, so no content
	// change can ever be claimed as an indent divergence.
	const prettier = 'type A = keyof // c\nB;';
	const ours = 'type A = keyof // c\n\tC;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('forced_continuation_indent', ctx);
	assertEquals(match, null);
});

// ─── format_ignore_preserved ────────────────────────────────────────────────

test('format_ignore_preserved: positive - tsv keeps the ignored construct verbatim', () => {
	const prettier = '// format-ignore\nconst a = { b: 1, c: 2 };';
	const ours = '// format-ignore\nconst   a = {b:   1,   c:   2};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('format_ignore_preserved', ctx);
	assertNotEquals(match, null);
});

test('format_ignore_preserved: negative - `prettier-ignore` alone explains nothing', () => {
	// Prettier honors its OWN directive, so a `prettier-ignore`d construct is
	// preserved by both tools and cannot be the cause of a divergence. Claiming on
	// any ignore-ish comment would excuse a real layout bug sitting next to one.
	const prettier = '// prettier-ignore\nconst a = { b: 1, c: 2 };';
	const ours = '// prettier-ignore\nconst   a = {b:   1,   c:   2};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('format_ignore_preserved', ctx);
	assertEquals(match, null);
});

test('format_ignore_preserved: negative - a real content change fails the safety gate', () => {
	// Suppressing formatting can only preserve layout. A token that actually differs
	// means something other than the directive is at work, and the whole-file
	// whitespace-only proof is what refuses to claim it.
	const prettier = '// format-ignore\nconst a = { b: 1 };';
	const ours = '// format-ignore\nconst   a = {b:   2};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('format_ignore_preserved', ctx);
	assertEquals(match, null);
});

test('format_ignore_preserved: negative - divergence ABOVE every directive', () => {
	// A hunk before the first directive cannot have been caused by one; leaving it
	// unclaimed keeps the file honestly `partial`.
	const prettier = 'const z = [1, 2];\n// format-ignore\nconst a = 1;';
	const ours = 'const   z = [1,   2];\n// format-ignore\nconst a = 1;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('format_ignore_preserved', ctx);
	assertEquals(match, null);
});

// ─── prettier_ignore_trailing_colon_head ────────────────────────────────────

test('prettier_ignore_trailing_colon_head: positive - prettier freezes the value under a `:`-trailing directive', () => {
	const prettier =
		'x = {\n\tk: // prettier-ignore\n\t\tfn([\n\t\t0, 0,\n\t\t1, 0\n\t]),\n\tm: 1\n};';
	const ours = 'x = {\n\tk: // prettier-ignore\n\t\tfn([0, 0, 1, 0]),\n\tm: 1\n};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('prettier_ignore_trailing_colon_head', ctx);
	assertNotEquals(match, null);
});

test('prettier_ignore_trailing_colon_head: negative - an own-line directive explains nothing', () => {
	// Alone on its line the directive is honored by BOTH formatters, so a divergence under it
	// cannot be the trailing placement's — it is some other layout difference.
	const prettier = 'x = {\n\tk:\n\t\t// prettier-ignore\n\t\tfn([\n\t\t0, 0\n\t]),\n};';
	const ours = 'x = {\n\tk:\n\t\t// prettier-ignore\n\t\tfn([0, 0]),\n};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('prettier_ignore_trailing_colon_head', ctx);
	assertEquals(match, null);
});

test('prettier_ignore_trailing_colon_head: negative - a real content change fails the proof', () => {
	const prettier = 'x = {\n\tk: // prettier-ignore\n\t\tfn([\n\t\t0, 0\n\t]),\n};';
	const ours = 'x = {\n\tk: // prettier-ignore\n\t\tfn([0, 1]),\n};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('prettier_ignore_trailing_colon_head', ctx);
	assertEquals(match, null);
});

test('prettier_ignore_trailing_colon_head: negative - a hunk past the frozen value', () => {
	// The window is the value's own lines; a sibling property's whitespace difference is not
	// the directive's, and leaving it unclaimed keeps the file honestly `partial`.
	const prettier = 'x = {\n\tk: // prettier-ignore\n\t\tfn(1),\n\tm: [1, 2]\n};';
	const ours = 'x = {\n\tk: // prettier-ignore\n\t\tfn(1),\n\tm: [1,   2]\n};';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('prettier_ignore_trailing_colon_head', ctx);
	assertEquals(match, null);
});

test('prettier_ignore_trailing_colon_head: negative - a `case` label is not a value head', () => {
	// A `case` / `default` `:` heads a statement list; nothing pins what prettier freezes under a
	// directive trailing it, so the detector leaves the hunk unexplained.
	const prettier = 'switch (x) {\n\tcase 1: // prettier-ignore\n\t\tfn([1,   2]);\n}';
	const ours = 'switch (x) {\n\tcase 1: // prettier-ignore\n\t\tfn([1, 2]);\n}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('prettier_ignore_trailing_colon_head', ctx);
	assertEquals(match, null);
});

// ─── comment_preserved ──────────────────────────────────────────────────────

test('comment_preserved: positive - prettier drops a MULTI-LINE block comment', () => {
	// The comment spans two of our lines, so neither carries a complete `/* … */`
	// and the per-line pass sees nothing strippable. The joined compare is what
	// claims it.
	const prettier = '{@debug x}';
	const ours = '{@debug /* c\n */ x}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('comment_preserved', ctx);
	assertNotEquals(match, null);
});

test('comment_preserved: negative - prettier RELOCATES the comment (not a drop)', () => {
	// Both sides carry the comment — prettier hoisted it out of the brackets rather
	// than dropping it. Stripping comments makes the two sides equal either way, so
	// the joined compare would claim it without the "prettier's side has no comment"
	// guard. It must not: this is a relocation for `comment_position`, it moves no
	// characters, and `comment_preserved` declares `may_alter_char_frequency` — so a
	// mis-claim here could vouch a SAFETY differential it has no business vouching.
	const prettier = 'type X = A /* c\n\td */[K];';
	const ours = 'type X =\n\tA[/* c\n\td */\n\tK];';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('comment_preserved', ctx);
	assertEquals(match, null);
});

// ─── css_comment_stable_quirk ───────────────────────────────────────────────

test('css_comment_stable_quirk: positive - comment before { in at-rule', () => {
	const prettier = '<style>\n@media screen/* comment */ {\n\tdiv { color: red; }\n}\n</style>';
	const ours = '<style>\n@media screen /* comment */ {\n\tdiv { color: red; }\n}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_comment_stable_quirk', ctx);
	assertNotEquals(match, null);
});

test('css_comment_stable_quirk: positive - CSS language', () => {
	const prettier = '@media screen/* comment */ {\n\tdiv { color: red; }\n}';
	const ours = '@media screen /* comment */ {\n\tdiv { color: red; }\n}';
	const ctx = make_context(ours, prettier, 'css');
	const match = run_pattern('css_comment_stable_quirk', ctx);
	assertNotEquals(match, null);
});

test('css_comment_stable_quirk: negative - TypeScript comment (not CSS)', () => {
	const prettier = 'if (x) /* comment */ {\n\tconsole.log(1);\n}';
	const ours = 'if (x) /* comment */\n{\n\tconsole.log(1);\n}';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('css_comment_stable_quirk', ctx);
	assertEquals(match, null);
});

// ─── empty_statement_removal ────────────────────────────────────────────────

test('empty_statement_removal: positive - standalone ; removed', () => {
	const prettier = '<script>\n;\n;\nconst x = 1;\n</script>';
	const ours = '<script>\nconst x = 1;\n</script>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('empty_statement_removal', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.confidence, 'certain');
});

test('empty_statement_removal: negative - semicolons in for(;;)', () => {
	const prettier = 'for (;;) {\n\tbreak;\n}';
	const ours = 'for (;;) {\n\tbreak;\n}';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(ctx.hunks.length, 0);
});

test('empty_statement_removal: negative - normal statement semicolons', () => {
	const prettier = 'const x = 1;\nconst y = 2;';
	const ours = 'const x = 1;\nconst y = 3;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('empty_statement_removal', ctx);
	assertEquals(match, null);
});

// ─── nullable_union_type_argument ───────────────────────────────────────────

test('nullable_union_type_argument: positive - generic with | null wraps', () => {
	// Need prettier line > 100 chars with generic union
	const prettier =
		'function processWithVeryLongFunctionName(input: SomeVeryLongParameterType): Promise<VeryLongReturnTypeName | null> {';
	const ours =
		'function processWithVeryLongFunctionName(\n\tinput: SomeVeryLongParameterType,\n): Promise<\n\tVeryLongReturnTypeName | null\n> {';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('nullable_union_type_argument', ctx);
	assertNotEquals(match, null);
});

test('nullable_union_type_argument: positive - `null` first', () => {
	const prettier =
		'\taaaaaaaaaaaaaaaaaaaaaaaa03: Promise<null | Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb>;';
	const ours =
		'\taaaaaaaaaaaaaaaaaaaaaaaa03: Promise<\n\t\tnull | Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n\t>;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('nullable_union_type_argument', ctx);
	assertNotEquals(match, null);
});

test('nullable_union_type_argument: positive - member with breakable type arguments kept whole', () => {
	const prettier = 'type A = Promise<Map<\n\tKkkk,\n\tVvvv\n> | null>;';
	const ours = 'type A =\n\tPromise<Map<Kkkk, Vvvv> | null>;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('nullable_union_type_argument', ctx);
	assertNotEquals(match, null);
});

test('nullable_union_type_argument: negative - generic without union', () => {
	const prettier = 'function foo(): Promise<string> {';
	const ours = 'function foo(): Promise<\n\tstring\n> {';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('nullable_union_type_argument', ctx);
	assertEquals(match, null);
});

test('nullable_union_type_argument: negative - `| undefined` is not in the set', () => {
	const prettier =
		'function processWithVeryLongFunctionName(input: SomeVeryLongParameterType): Promise<VeryLongReturnTypeName | undefined> {';
	const ours =
		'function processWithVeryLongFunctionName(\n\tinput: SomeVeryLongParameterType,\n): Promise<\n\tVeryLongReturnTypeName | undefined\n> {';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('nullable_union_type_argument', ctx);
	assertEquals(match, null);
});

// ─── non_null_paren_base ────────────────────────────────────────────────────

test('non_null_paren_base: positive - tsv hangs parens, prettier hugs ))!.', () => {
	// Prettier hugs the inner call: `))!.ok` collapses on one line.
	const prettier =
		'\tconst ok = (await call(\n\t\tapplicationObjectLong,\n\t\tspecificationObjectLong,\n\t\thh,\n\t))!.ok;';
	// tsv hangs the outer parens: `)` on its own line, then `)!.ok;`.
	const ours =
		'\tconst ok = (\n\t\tawait call(\n\t\t\tapplicationObjectLong,\n\t\t\tspecificationObjectLong,\n\t\t\thh,\n\t\t)\n\t)!.ok;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('non_null_paren_base', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'non_null_paren_base');
});

test('non_null_paren_base: negative - no `!` (plain trailing member matches prettier)', () => {
	// Without the non-null `!`, prettier has no `))!.` hug and tsv emits `).ok` —
	// the detector must not claim a plain trailing-member break.
	const prettier =
		'\tconst ok = (await call(\n\t\tapplicationObjectLong,\n\t\tspecificationObjectLong,\n\t\thh,\n\t)).ok;';
	const ours = '\tconst ok = (await call(\n\t\tapplicationObjectLong,\n\t\thh,\n\t))\n\t\t.ok;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('non_null_paren_base', ctx);
	assertEquals(match, null);
});

// ─── nested_await_callee ─────────────────────────────────────────────────

test('nested_await_callee: positive - broken pair folds onto ours, nested too', () => {
	const prettier =
		'\t\tawait (\n\t\t\tawait w()\n\t\t)(a, b);\n\t\tawait (\n\t\t\tawait (\n\t\t\t\tawait w()\n\t\t\t)()\n\t\t)();';
	const ours = '\t\tawait (await w())(a, b);\n\t\tawait (await (await w())())();';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('nested_await_callee', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.hunk_indices, [0]);
});

test('nested_await_callee: positive - past the width, ours breaks the arguments', () => {
	const name = 'w'.repeat(80);
	const prettier = `\tawait (\n\t\tawait ${name}()\n\t)(a, b);`;
	const ours = `\tawait (await ${name}())(\n\t\ta,\n\t\tb\n\t);`;
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('nested_await_callee', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.hunk_indices, [0]);
});

test('nested_await_callee: negative - ours breaks arguments that fit', () => {
	// The joined call fits, so ours' broken list is no owed break: not the cataloged shape.
	const prettier = '\tawait (\n\t\tawait w()\n\t)(a, b);';
	const ours = '\tawait (await w())(\n\t\ta,\n\t\tb\n\t);';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(run_pattern('nested_await_callee', ctx), null);
});

test('nested_await_callee: negative - a member object, not a callee', () => {
	// The inner pair is the object of `?.y`, outside the cataloged callee shape.
	const prettier = '\tawait (\n\t\tawait (\n\t\t\tawait x\n\t\t)?.y()\n\t)?.z();';
	const ours = '\tawait (\n\t\tawait (await x)?.y()\n\t)?.z();';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(run_pattern('nested_await_callee', ctx), null);
});

test('nested_await_callee: negative - another byte moved', () => {
	const prettier = '\tawait (\n\t\tawait w()\n\t)();';
	const ours = '\tawait (await w())(); // c';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(run_pattern('nested_await_callee', ctx), null);
});

test('nested_await_callee: negative - ours over the print width', () => {
	// Past the width the pair must break; a flat ours line there is a tsv bug, not the fork.
	const name = 'w'.repeat(90);
	const prettier = `\tawait (\n\t\tawait ${name}()\n\t)();`;
	const ours = `\tawait (await ${name}())();`;
	const ctx = make_context(ours, prettier, 'typescript');
	assert_ours_overruns(ctx);
	assertEquals(run_pattern('nested_await_callee', ctx), null);
});

test('nested_await_callee: negative - an identifier ending in `await`', () => {
	const prettier = '\txawait (\n\t\tawait w()\n\t)();';
	const ours = '\txawait (await w())();';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(run_pattern('nested_await_callee', ctx), null);
});

// ─── mixed_logical_tail_glued ────────────────────────────────────────────

test('mixed_logical_tail_glued: positive - tail joined to the broken head', () => {
	const prettier =
		'\tconst a =\n\t\tok &&\n\t\t(list.some((item) => {\n\t\t\treturn test(item);\n\t\t}) ??\n\t\t\tfalse);';
	const ours =
		'\tconst a =\n\t\tok &&\n\t\t(list.some((item) => {\n\t\t\treturn test(item);\n\t\t}) ?? false);';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('mixed_logical_tail_glued', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.hunk_indices, [0]);
});

test('mixed_logical_tail_glued: negative - more than the tail moved', () => {
	// Ours glues two tail operands: not the one-operand shape the catalog sanctions.
	const prettier = '\t\t}) ??\n\t\t\tfallback ??\n\t\t\tfalse);';
	const ours = '\t\t}) ?? fallback ?? false);';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(run_pattern('mixed_logical_tail_glued', ctx), null);
});

test('mixed_logical_tail_glued: negative - a `&&` tail is not the pair', () => {
	const prettier = '\t\t}) &&\n\t\t\tfalse);';
	const ours = '\t\t}) && false);';
	const ctx = make_context(ours, prettier, 'typescript');
	assertEquals(run_pattern('mixed_logical_tail_glued', ctx), null);
});

test('mixed_logical_tail_glued: negative - ours over the print width', () => {
	const operand = 'f'.repeat(90);
	const prettier = `\t\t}) ??\n\t\t\t${operand});`;
	const ours = `\t\t}) ?? ${operand});`;
	const ctx = make_context(ours, prettier, 'typescript');
	assert_ours_overruns(ctx);
	assertEquals(run_pattern('mixed_logical_tail_glued', ctx), null);
});

// ─── template_embedded_verbatim ───────────────────────────────────────────

test('template_embedded_verbatim: positive - html body collapsed by prettier', () => {
	const ours = '\tconst t = html`<div>  {{label}}  </div>`;';
	const prettier = '\tconst t = html`<div>{{label}}</div>`;';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('template_embedded_verbatim', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'template_embedded_verbatim');
	assertEquals(match!.confidence, 'certain');
});

test('template_embedded_verbatim: positive - css body expanded by prettier', () => {
	const ours = '\tconst s = css`.a{color:red}`;';
	const prettier = '\tconst s = css`\n\t\t.a {\n\t\t\tcolor: red;\n\t\t}\n\t`;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('template_embedded_verbatim', ctx);
	assertNotEquals(match, null);
});

test('template_embedded_verbatim: negative - unrecognized tag (no embedded formatting)', () => {
	// `sql` is not an embedded-language tag prettier reformats, so a diff on a
	// `sql`…`` template must not be claimed.
	const ours = '\tconst q = sql`SELECT 1`;';
	const prettier = '\tconst q = sql`SELECT 2`;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('template_embedded_verbatim', ctx);
	assertEquals(match, null);
});

// ─── field_key_quoted ─────────────────────────────────────────────────────

// The pattern reads the source (a KEPT key was written quoted), so these contexts carry
// one: tsv's own output, which is a fixed point, unless a case names another.

test('field_key_quoted: positive - auto-accessor key kept quoted', () => {
	const ours = "class A {\n\taccessor 'a': string;\n\tstatic accessor 'c' = 2;\n}";
	const prettier = 'class A {\n\taccessor a: string;\n\tstatic accessor c = 2;\n}';
	const ctx = make_context(ours, prettier, 'typescript', ours);
	const match = run_pattern('field_key_quoted', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'field_key_quoted');
	assertEquals(match!.confidence, 'certain');
});

test('field_key_quoted: positive - abstract and decorated field keys kept quoted', () => {
	const ours =
		"abstract class B {\n\tabstract readonly 'b': number;\n\t@dec accessor 'd': string;\n}";
	const prettier =
		'abstract class B {\n\tabstract readonly b: number;\n\t@dec accessor d: string;\n}';
	const ctx = make_context(ours, prettier, 'svelte', ours);
	const match = run_pattern('field_key_quoted', ctx);
	assertNotEquals(match, null);
});

test('field_key_quoted: positive - plain field keys of a .js file kept quoted', () => {
	// The corpus shape (js/quote-props/classes.js): prettier's `babel` parser unquotes
	// every class field key, tsv keeps the quotes. Each shape alone, so each must be
	// claimed by itself — the first is the value that spells its own key.
	const cases: Array<[string, string]> = [
		["class C {\n\tc1 = 'c1';\n\t'c2' = 'c2';\n}", "class C {\n\tc1 = 'c1';\n\tc2 = 'c2';\n}"],
		["class C {\n\t'a' = 1;\n}", 'class C {\n\ta = 1;\n}'],
		["class C {\n\t'b';\n}", 'class C {\n\tb;\n}'],
		["class C {\n\tstatic 'd' = 1;\n}", 'class C {\n\tstatic d = 1;\n}']
	];
	for (const [ours, prettier] of cases) {
		const ctx = make_context(ours, prettier, 'typescript', ours);
		assertNotEquals(run_pattern('field_key_quoted', ctx), null);
	}
});

test('field_key_quoted: positive - a double-quoted source spelling', () => {
	const ours = "class C {\n\taccessor 'a' = 1;\n}";
	const prettier = 'class C {\n\taccessor a = 1;\n}';
	const ctx = make_context(ours, prettier, 'typescript', 'class C { accessor "a" = 1 }');
	assertNotEquals(run_pattern('field_key_quoted', ctx), null);
});

test('field_key_quoted: negative - enum member key (same direction)', () => {
	// Prettier unquotes an enum member key too and tsv keeps it — the SAME direction as a
	// field key, but another construct. A member ends in `,` or nothing, never `;`, so the
	// bare arm does not claim it; claiming it would mask that difference.
	for (const tail of ['', ',']) {
		const ours = `enum E {\n\t'a' = 'a',\n\t'b' = 'b'${tail}\n}`;
		const prettier = `enum E {\n\ta = 'a',\n\tb = 'b'${tail}\n}`;
		const ctx = make_context(ours, prettier, 'typescript', ours);
		assertEquals(run_pattern('field_key_quoted', ctx), null);
	}
});

test('field_key_quoted: negative - object, type-member and method keys', () => {
	const cases: Array<[string, string]> = [
		// object property
		["const o = {\n\t'a': 1,\n\t'b': 2\n};", 'const o = {\n\ta: 1,\n\tb: 2\n};'],
		// interface member (a `:` tail, which the bare arm never takes)
		["interface I {\n\t'a': string;\n}", 'interface I {\n\ta: string;\n}'],
		// class method key
		["class C {\n\t'm'() {}\n}", 'class C {\n\tm() {}\n}'],
		// plain annotated field: prettier's TypeScript parsers keep it, so the bare arm has
		// no `:` tail to claim one with
		["class C {\n\t'a': string;\n}", 'class C {\n\ta: string;\n}']
	];
	for (const [ours, prettier] of cases) {
		const ctx = make_context(ours, prettier, 'typescript', ours);
		assertEquals(run_pattern('field_key_quoted', ctx), null);
	}
});

test('field_key_quoted: negative - the reverse direction is not claimed', () => {
	// tsv unquoting a field key prettier keeps quoted would be a regression, not this
	// divergence.
	const ours = 'class C {\n\taccessor a: string;\n\tb = 1;\n}';
	const prettier = "class C {\n\taccessor 'a': string;\n\t'b' = 1;\n}";
	const ctx = make_context(ours, prettier, 'typescript', prettier);
	assertEquals(run_pattern('field_key_quoted', ctx), null);
});

test('field_key_quoted: negative - a line-initial string VALUE is not a key', () => {
	// An assignment that breaks after its `=` puts the string value at line start, and the
	// value may spell its own target (`kind = 'kind'`). That is a layout difference, not a
	// kept key: prettier's line is not tsv's line with one pair of quotes dropped.
	const cases: Array<[string, string]> = [
		["class C {\n\tkind =\n\t\t'kind';\n}", "class C {\n\tkind = 'kind';\n}"],
		["class C {\n\tstatic kind =\n\t\t'kind';\n}", "class C {\n\tstatic kind = 'kind';\n}"],
		["kind =\n\t'kind';", "kind = 'kind';"]
	];
	for (const [ours, prettier] of cases) {
		const ctx = make_context(ours, prettier, 'typescript', ours);
		assertEquals(run_pattern('field_key_quoted', ctx), null);
	}
});

test('field_key_quoted: negative - anything else moving on the key line', () => {
	// The divergence drops one pair of quotes and nothing else, so a line that also
	// re-spaces its value, breaks after its `=`, re-spells its type, changes or reorders
	// its modifiers, loses a comment, carries a second quoted key, or names another member
	// is not claimed.
	const cases: Array<[string, string]> = [
		["class C {\n\t'a' = f(1,2);\n}", 'class C {\n\ta = f(1, 2);\n}'],
		["class C {\n\t'a';\n}", 'class C {\n\ta = 1;\n}'],
		["class C {\n\taccessor 'a' =\n\t\tb;\n}", 'class C {\n\taccessor a = b;\n}'],
		["class C {\n\taccessor 'a': Array<string>;\n}", 'class C {\n\taccessor a: string[];\n}'],
		[
			"abstract class C {\n\tabstract 'a': string;\n}",
			'abstract class C {\n\tabstract readonly a: string;\n}'
		],
		["class C {\n\tstatic accessor 'a' = 1;\n}", 'class C {\n\taccessor static a = 1;\n}'],
		["class C {\n\tstatic accessor 'a' = 1;\n}", 'class C {\n\tdeclare a: string;\n}'],
		["class C {\n\taccessor 'a' = 1; // c\n}", 'class C {\n\taccessor a = 1;\n}'],
		["class C {\n\taccessor 'a' = { 'b': 1 };\n}", 'class C {\n\taccessor a = { b: 1 };\n}'],
		["class C {\n\taccessor 'a': string;\n\tx = 1;\n}", 'class C {\n\tprivate a;\n\tx = 1;\n}'],
		// a METHOD key is not a field key: both formatters unquote it, so a kept one is a bug
		[
			"abstract class C {\n\tabstract 'm'?(): void;\n}",
			'abstract class C {\n\tabstract m?(): void;\n}'
		]
	];
	for (const [ours, prettier] of cases) {
		const ctx = make_context(ours, prettier, 'typescript', ours);
		assertEquals(run_pattern('field_key_quoted', ctx), null);
	}
});

test('field_key_quoted: negative - another changed line in the same hunk', () => {
	// The whole hunk must be this divergence. A value that wraps differently under a kept
	// key, or an unrelated neighbour that moved, leaves the hunk unexplained.
	const cases: Array<[string, string]> = [
		[
			"class C {\n\taccessor 'a' =\n\t\tf(1,\n\t\t\t2);\n}",
			'class C {\n\taccessor a =\n\t\tf(1, 2);\n}'
		],
		[
			"class C {\n\taccessor 'a': string;\n\tb = f(1,2);\n}",
			'class C {\n\taccessor a: string;\n\tb = f(1, 2);\n}'
		]
	];
	for (const [ours, prettier] of cases) {
		const ctx = make_context(ours, prettier, 'typescript', ours);
		assertEquals(run_pattern('field_key_quoted', ctx), null);
	}
});

test('field_key_quoted: negative - a key the source never spelled as a string', () => {
	// A kept key was written quoted. Here the source is bare, so tsv would have ADDED the
	// quotes — a formatter bug, not this divergence.
	const cases: Array<[string, string, string]> = [
		["class C {\n\t'a' = 1;\n}", 'class C {\n\ta = 1;\n}', 'class C { a = 1 }'],
		[
			"class C {\n\taccessor 'a' = 1;\n}",
			'class C {\n\taccessor a = 1;\n}',
			'class C { accessor a = 1 }'
		],
		["'foo';\nx();", 'foo;\nx();', 'foo;\nx();']
	];
	for (const [ours, prettier, source] of cases) {
		const ctx = make_context(ours, prettier, 'typescript', source);
		assertEquals(run_pattern('field_key_quoted', ctx), null);
	}
});

test('field_key_quoted: negative - field value change is not a key difference', () => {
	// The field KEY is quoted on both sides; only the VALUE differs, so prettier's line is
	// not tsv's line minus a pair of quotes.
	const ours = "class C {\n\t'a' = 'x';\n}";
	const prettier = "class C {\n\t'a' = 'y';\n}";
	const ctx = make_context(ours, prettier, 'typescript', ours);
	assertEquals(run_pattern('field_key_quoted', ctx), null);
});

// ─── single_type_param_comma ──────────────────────────────────────────────

test('single_type_param_comma: positive - bare <T> vs prettier <T,>', () => {
	const prettier = '\tconst identity = <T,>(x: T) => x;';
	const ours = '\tconst identity = <T>(x: T) => x;';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('single_type_param_comma', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'single_type_param_comma');
	assertEquals(match!.confidence, 'certain');
});

test('single_type_param_comma: positive - const-modified <const T>', () => {
	const prettier = '\tconst arrow = <const T,>(x: T) => x;';
	const ours = '\tconst arrow = <const T>(x: T) => x;';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('single_type_param_comma', ctx);
	assertNotEquals(match, null);
});

test('single_type_param_comma: positive - default-only <T = string>', () => {
	const prettier = '\tconst withDefault = <T = string,>(x: T) => x;';
	const ours = '\tconst withDefault = <T = string>(x: T) => x;';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('single_type_param_comma', ctx);
	assertNotEquals(match, null);
});

test('single_type_param_comma: negative - not svelte (pure .ts agrees)', () => {
	// On the .ts path prettier strips the comma, so there is no divergence and the
	// language guard rejects regardless. Synthesize the diff to prove the guard fires.
	const prettier = '\tconst identity = <T,>(x: T) => x;';
	const ours = '\tconst identity = <T>(x: T) => x;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('single_type_param_comma', ctx);
	assertEquals(match, null);
});

test('single_type_param_comma: negative - multi-param <T, U> (interior comma)', () => {
	// `<T, U>` has an interior comma, so the `<...,>` single-param shape never matches.
	const prettier = '\tconst pair = <T, U>(a: T, b: U) => [a, b];';
	const ours = '\tconst pair = <T,U>(a: T, b: U) => [a, b];';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('single_type_param_comma', ctx);
	assertEquals(match, null);
});

test('single_type_param_comma: negative - both sides keep <T,> (no divergence)', () => {
	const prettier = '\tconst identity = <T,>(x: T) => x;';
	const ours = '\tconst identity = <T,>(x: T) => x;';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(ctx.hunks.length, 0);
	const match = run_pattern('single_type_param_comma', ctx);
	assertEquals(match, null);
});

// ─── block_comment_chain ──────────────────────────────────────────────────

test('block_comment_chain: positive - comment spacing before dot differs', () => {
	// Prettier intermediate: `a/* inner */ .b` (space before dot)
	// Ours/stable: `a /* inner */.b` (no space before dot)
	const prettier = '\t/* outer */ a/* inner */ .b\n\t\t.c(a);';
	const ours = '\t/* outer */ a /* inner */.b\n\t\t.c(a);';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('block_comment_chain', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'block_comment_chain');
	assertEquals(match!.confidence, 'likely');
});

test('block_comment_chain: positive - deeper chain member', () => {
	const prettier = '\t/* outer */ a.b/* inner */ .c\n\t\t.d(a);';
	const ours = '\t/* outer */ a.b /* inner */.c\n\t\t.d(a);';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('block_comment_chain', ctx);
	assertNotEquals(match, null);
});

test('block_comment_chain: negative - identical comment spacing', () => {
	const prettier = '\t/* comment */ a.b\n\t\t.c(a);';
	const ours = '\t/* comment */ a.b\n\t\t.c(a);';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('block_comment_chain', ctx);
	assertEquals(match, null);
});

test('block_comment_chain: negative - CSS (not applicable)', () => {
	const prettier = '\t/* comment */ .class { color: red; }';
	const ours = '\t/* comment */.class { color: red; }';
	const ctx = make_context(ours, prettier, 'css');
	const match = run_pattern('block_comment_chain', ctx);
	assertEquals(match, null);
});

// ─── fill_after_inline (additional) ───────────────────────────────────────

test('fill_after_inline: positive - <mark> element (expanded inline list)', () => {
	const longContent = 'x'.repeat(70);
	const prettier = `\t<p>Text <mark>${longContent}</mark> trailing text after inline element</p>`;
	const ours = `\t<p>Text <mark>${longContent}</mark>\n\ttrailing text after inline element</p>`;
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('fill_after_inline', ctx);
	assertNotEquals(match, null);
});

// ─── template_literal_width (additional) ──────────────────────────────────

test('template_literal_width: negative - short prettier line (not width-motivated)', () => {
	// Our side breaks at ${ but prettier's line is only ~40 chars.
	// Not width-motivated — likely a bug in our formatter.
	const prettier = '\tconst x = `hello ${name}`;';
	const ours = '\tconst x = `hello ${\n\t\tname\n\t}`;';
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = 'const x = `hello ${name}`;';
	const match = run_pattern('template_literal_width', ctx);
	assertEquals(match, null);
});

// ─── jsdoc_type_cast_parens ────────────────────────────────────────────────

test('jsdoc_type_cast_parens: positive - typescript (ours keeps, prettier-TS strips)', () => {
	// tsv preserves the cast parens (required for the assertion); prettier's
	// oxc-ts backend strips them in TS contexts.
	const prettier = '\tconst a = /** @type {A} */ document.activeElement;';
	const ours = '\tconst a = /** @type {A} */ (document.activeElement);';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('jsdoc_type_cast_parens', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'jsdoc_type_cast_parens');
});

test('jsdoc_type_cast_parens: negative - @satisfies without paren difference', () => {
	// Both sides have the same parens — no divergence
	const prettier = '\tconst a = /** @satisfies {A} */ (fn(x));';
	const ours = '\tconst a = /** @satisfies {A} */ (fn(x));';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('jsdoc_type_cast_parens', ctx);
	assertEquals(match, null);
});

test('jsdoc_type_cast_parens: negative - reverse direction (ours strips) not claimed', () => {
	// If OURS dropped the parens and prettier kept them, that would be a bug — the
	// detector must NOT claim it (claiming an ours-side strip masks a real loss).
	const prettier = '\tconst a = /** @type {A} */ (fn(x));';
	const ours = '\tconst a = /** @type {A} */ fn(x);';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('jsdoc_type_cast_parens', ctx);
	assertEquals(match, null);
});

// ─── member_expression_call (additional) ──────────────────────────────────

test('member_expression_call: positive - import.meta.resolve (path_calls_long)', () => {
	// The fixture `path_calls_long_prettier_divergence`'s `import.meta.resolve` site.
	const prettier =
		"\tconst f = import.meta\n\t\t.resolve('./aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa');\n";
	const ours =
		"\tconst f = import.meta.resolve(\n\t\t'./aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'\n\t);\n";
	const match = run_pattern('member_expression_call', make_context(ours, prettier, 'typescript'));
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'member_expression_call');
});

// ─── block_expression_logical (additional) ────────────────────────────────

test('block_expression_logical: positive - || at start of line in ours', () => {
	const prettier = '{#if someCondition || anotherCondition || thirdCondition}content{/if}';
	const ours = '{#if someCondition\n\t|| anotherCondition\n\t|| thirdCondition}content{/if}';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('block_expression_logical', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'block_expression_logical');
});

// ─── css_atrule_spec_spacing (additional) ─────────────────────────────────

test('css_atrule_spec_spacing: positive - not( missing space', () => {
	const prettier = '<style>\n@media not(print) {\n\tdiv { color: red; }\n}\n</style>';
	const ours = '<style>\n@media not (print) {\n\tdiv { color: red; }\n}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_atrule_spec_spacing', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.confidence, 'certain');
});

// ─── comment_position (additional) ────────────────────────────────────────

test('comment_position: negative - short comment text matches incidentally', () => {
	// Comment text "x" is very short (< 3 chars) and would match incidentally
	// in prettier's output (e.g., inside variable names). Should NOT claim.
	const prettier = 'const max = 1;\nconst y = 2;';
	const ours = 'const max = 1;\n// x\nconst y = 2;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertEquals(match, null);
});

test('comment_position: negative - comment text in code but not as comment', () => {
	// Comment "map" (3+ chars) exists in prettier output but only as a method
	// name (arr.map), NOT as a comment. Should NOT claim as moved comment.
	const prettier = 'const result = arr.map(x => x * 2);\nconst y = 2;';
	const ours = '// map\nconst result = arr.map(x => x * 2);\nconst y = 2;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertEquals(match, null);
});

test('comment_position: positive - retained-paren-union line-comment expansion', () => {
	// A preserved line comment inside a parenthesized union forces tsv to expand
	// the member to its broken leading-`|` form; Prettier keeps it inline and
	// relocates the comment. Only separator/paren layout differs (same members,
	// same comment text) — claim it via the union-layout fallback.
	const prettier = 'type T =\n\t| (A | B) // comment 1\n\t| D;';
	const ours = 'type T =\n\t| (\n\t\t| A\n\t\t| B // comment 1\n\t)\n\t| D;';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertNotEquals(match, null);
});

test('comment_position: negative - dropped union separator not masked by layout strip', () => {
	// Same identifiers and same comment, but ours DROPS a union `|` (a real
	// content loss). The separator-count guard (ours `|` count < prettier's) must
	// reject so the union-layout fallback never masks a dropped separator.
	const prettier = 'type T = A | B; // comment';
	const ours = 'type T = A B; // comment';
	const ctx = make_context(ours, prettier, 'typescript');
	const match = run_pattern('comment_position', ctx);
	assertEquals(match, null);
});

// ─── css_comment_stable_quirk (additional) ────────────────────────────────

test('css_comment_stable_quirk: negative - one-sided comment not in other output', () => {
	// Comment on our side only, but text doesn't exist in prettier's output.
	// Should NOT claim as a comment position divergence.
	const prettier = '<style>\n.a { color: red; }\n</style>';
	const ours = '<style>\n.a { /* new-unique-text */ color: red; }\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_comment_stable_quirk', ctx);
	assertEquals(match, null);
});

// ─── fill_101_boundary covers multiline_value_inline_long ─────────────────

test('fill_101_boundary: positive - multiline attr inline long text', () => {
	// Prettier keeps trailing text on one line (102 chars), we break at word boundary
	const prettier =
		'\t> text1 text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 text13 text14 text15_ x';
	const ours =
		'\t> text1 text2 text3 text4 text5 text6 text7 text8 text9 text10 text11 text12 text13 text14 text15_\n\tx';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('fill_101_boundary', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'fill_101_boundary');
});

// ─── jsdoc_type_cast_parens in a svelte lang="ts" context ─────────────────

test('jsdoc_type_cast_parens: positive - svelte lang=ts (ours keeps, prettier strips)', () => {
	// In `<script lang="ts">` prettier routes to oxc-ts and strips; tsv preserves.
	const prettier = '\tconst a = b.map((x) => /** @type {A} */ fn(x));';
	const ours = '\tconst a = b.map((x) => /** @type {A} */ (fn(x)));';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('jsdoc_type_cast_parens', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'jsdoc_type_cast_parens');
});

// ─── Overmatch-rejection negative tests (ours-side evidence guards) ─────────
//
// Each of these is a real formatting BUG (or content loss) on a line that
// looks like a known divergence. The ours-side guard added to the detector
// must REJECT it — claiming would mask a bug, and in corpus_compare_format can mask a
// data-loss safety violation by reclassifying it as known_divergence.

test('member_expression_call: negative - bug collapses what prettier expanded (no re-wrap)', () => {
	// `require.resolve(` is present, but ours COLLAPSED the call onto one line
	// while prettier kept it expanded — the opposite of the documented divergence
	// (ours expands). added_lines.length is not > removed_lines.length → reject.
	const prettier = 'const p = require.resolve(\n\t"x",\n);';
	const ours = 'const p = require.resolve("x");';
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = 'const p = require.resolve("x");';
	const match = run_pattern('member_expression_call', ctx);
	assertEquals(match, null);
});

test('member_expression_call: negative - module pattern only on prettier side', () => {
	// The module pattern appears only in prettier's removed lines; ours rewrote
	// the expression to something else (e.g. dropped `require.resolve`). The
	// divergent break must be in OUR output to claim — reject.
	const prettier = 'const p = require.resolve(\n\t"x",\n);';
	const ours = 'const p = foo(\n\t"x",\n\t"y",\n);';
	const ctx = make_context(ours, prettier, 'typescript');
	ctx.source = 'const p = require.resolve("x");';
	const match = run_pattern('member_expression_call', ctx);
	assertEquals(match, null);
});

test('short_expr_100: negative - bug in 101-110 band without legitimate break', () => {
	// Prettier's `{#if` line is in the 101-110 band, but ours did NOT break the
	// block condition — it mangled the line in place (same line count). Claiming
	// purely from the prettier width would mask this bug → reject.
	const expr = 'a'.repeat(65);
	const prettier = `{#if typeof ${expr} === 'string'}content{/if}`;
	const ours = `{#if typeof ${expr} === "string"}content{/if}`;
	const ctx = make_context(ours, prettier, 'svelte');
	const vw = visual_width(prettier);
	assertEquals(vw > 100 && vw <= 110, true, `Expected width 101-110, got ${vw}`);
	const match = run_pattern('short_expr_100', ctx);
	assertEquals(match, null);
});

test('short_expr_100: negative - ours broke the block and still left an over-width line', () => {
	// The other half of the guard, and the one this detector hand-rolled its way around: ours
	// DOES break the condition out (more added lines than removed) and still emits a
	// 131-column line with spaces in it. Re-breaking is not the claim.
	const expr = 'a'.repeat(65);
	const prettier = `{#if typeof ${expr} === 'string'}content{/if}`;
	const wide = `\ttypeof ${expr} === 'string' && ${'b'.repeat(40)}`;
	const ours = `{#if\n${wide}\n}content{/if}`;
	const ctx = make_context(ours, prettier, 'svelte');
	const vw = visual_width(prettier);
	assertEquals(vw > 100 && vw <= 110, true, `Expected width 101-110, got ${vw}`);
	assert_ours_overruns(ctx);
	assertEquals(ctx.hunks[0].added_lines.length > ctx.hunks[0].removed_lines.length, true);
	assertEquals(run_pattern('short_expr_100', ctx), null);
});

test('fill_after_inline: negative - long inline-close line, ours did not re-wrap', () => {
	// Prettier's line has a long inline close tag (> 100), but ours emitted the
	// same long line (no legitimate fill break — a different edit on it). Without
	// the re-wrap guard this would be claimed purely from prettier's width.
	const longContent = 'x'.repeat(90);
	const prettier = `\t<p>Some text <span>${longContent}</span> more</p>`;
	const ours = `\t<p>Some text <span>${longContent}</span> MORE</p>`;
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('fill_after_inline', ctx);
	assertEquals(match, null);
});

/**
 * A 104-column run of four-letter words — over the limit with a fill seam every fifth
 * column, so `overrun_is_forced` can never excuse it. The width tests that mean "tsv
 * declined a break it had" use this rather than a bare `'y'.repeat(105)`, which is a
 * single word and therefore a genuinely unbreakable atom.
 */
const breakable_over_width = Array.from({ length: 21 }, () => 'yyyy').join(' ');

test('fill_101_boundary: negative - we break more but still leave an over-width line', () => {
	// prettier [6, 100, 5] vs ours [6, 104, 12, 5]: tsv breaks the 100-column line into
	// MORE lines than prettier had and still emits one at 104 that had breaks to spend. The
	// old case-1 arm ("added_lines.length > removed_lines.length") graded nobody's width, so
	// this filed a real over-width bug as the sanctioned print-width divergence — exactly the
	// laundering `width:audit` cannot see off the fixture tree. The ours-side width check
	// rejects it.
	const prettier = `before\n${'x'.repeat(100)}\nafter`;
	const ours = `before\n${breakable_over_width}\n${'z'.repeat(12)}\nafter`;
	const ctx = make_context(ours, prettier, 'svelte');
	// Confirm the shape: one hunk, ours added MORE lines than it removed, one of them wide.
	assertEquals(ctx.hunks.length, 1);
	assertEquals(ctx.hunks[0].added_lines.length > ctx.hunks[0].removed_lines.length, true);
	assertEquals(
		ctx.hunks[0].added_lines.some((l) => visual_width(l) > 100),
		true
	);
	assertEquals(run_pattern('fill_101_boundary', ctx), null);
});

test('fill_101_boundary: positive - the over-width ours line is an unbreakable atom', () => {
	// The forced-overrun licence: ours moved the glued comment+word unit to its own line
	// (spending the only break the run had) and it still lands at 101, because the comment
	// alone is wider than print width. `svelte/elements/…/fill_after_comment_glued_midline`
	// case 3 is this shape; the strict "every ours line <= 100" reading filed it unexplained.
	const unit = `<!--${'pad '.repeat(23)}pad-->text1`;
	const prettier = `<p>\n\tfoo ${unit}\n\ttext2\n</p>`;
	const ours = `<p>\n\tfoo\n\t${unit}\n\ttext2\n</p>`;
	const ctx = make_context(ours, prettier, 'svelte');
	// Confirm the shape: ours really does still exceed the limit on the moved unit.
	assert_ours_overruns(ctx);
	assertNotEquals(run_pattern('fill_101_boundary', ctx), null);
});

test('fill_101_boundary: negative - a {tag} outside the comment is a seam', () => {
	// The over-match rejection for the licence above. Same shape, but the moved unit carries
	// a `{tag}` outside the comment, which breaks internally — a seam tsv declined. Only the
	// comment's own interior is un-re-wrappable, never the markup around it.
	const unit = `<!--${'pad '.repeat(21)}pad-->{some.long.member.chain}`;
	const prettier = `<p>\n\tfoo ${unit}\n\ttext2\n</p>`;
	const ours = `<p>\n\tfoo\n\t${unit}\n\ttext2\n</p>`;
	const ctx = make_context(ours, prettier, 'svelte');
	assert_ours_overruns(ctx);
	assertEquals(run_pattern('fill_101_boundary', ctx), null);
});

test('fill_101_boundary: negative - the atom licence does not reach into a <script>', () => {
	// REGION SCOPING, held against its own control. A seam-free line is an atom in Svelte TEXT
	// and means nothing two lines away: a member chain breaks with no whitespace in it at all.
	// The SAME 111-column, whitespace-free line is claimed in the template (the control) and
	// must not be inside a `<script>`, so the region is the only thing separating them.
	const chain = `${'a.bbbbbbbbb'.repeat(9)}.cccccccc;`;
	assertEquals(visual_width(`\t${chain}`) > 100, true);

	const in_text = make_context(
		`<p>\n\tfoo\n\t${chain}\n</p>`,
		`<p>\n\tfoo ${chain}\n</p>`,
		'svelte'
	);
	assertNotEquals(run_pattern('fill_101_boundary', in_text), null);

	const in_script = make_context(
		`<script>\n\t${chain}\n</script>`,
		`<script>\n\tx;\n\t${'y'.repeat(99)};\n</script>`,
		'svelte'
	);
	assert_ours_overruns(in_script);
	assertEquals(run_pattern('fill_101_boundary', in_script), null);
});

test('fill_101_boundary: negative - a truncated <script> region does not open the licence', () => {
	// The region scanner is non-greedy, so a `</script>` written inside a STRING closes the
	// region early and strands the rest of the script OUTSIDE it — which would hand the tail's
	// JS the Svelte-text atom licence. Proven reachable before the reliability check went in:
	// this same member chain was claimed. The markers no longer pair up, so the whole file
	// falls back to the strict reading.
	const chain = `${'a.bbbbbbbbb'.repeat(9)}.cccccccc;`;
	const lead = `\tconst s = '</script>';`;
	const ctx = make_context(
		`<script>\n${lead}\n\t${chain}\n</script>`,
		`<script>\n${lead}\n\tx;\n\t${'y'.repeat(99)};\n</script>`,
		'svelte'
	);
	// Confirm the shape: the region really is truncated, so the chain looks like template.
	assertEquals(ctx.ours_code_regions_reliable, false);
	assert_ours_overruns(ctx);
	assertEquals(run_pattern('fill_101_boundary', ctx), null);
});

test('fill_101_boundary: negative - removal-only hunk (empty added_lines)', () => {
	// A prettier line >= 100 chars that we simply DELETED (no added lines). The
	// `added_lines.every(...)` width guard is vacuously true for empty arrays —
	// requiring added_lines.length > 0 keeps a deleted long line from being
	// claimed as a print-width rewrap.
	const longLine = '\t' + 'x'.repeat(103); // visual width 105
	const prettier = `before\n${longLine}\nafter`;
	const ours = 'before\nafter';
	const ctx = make_context(ours, prettier, 'svelte');
	// Confirm the hunk really is removal-only.
	assertEquals(ctx.hunks.length, 1);
	assertEquals(ctx.hunks[0].added_lines.length, 0);
	const match = run_pattern('fill_101_boundary', ctx);
	assertEquals(match, null);
});

// ─── css_scss_directive_number (positive + negative) ───────────────────────

test('css_scss_directive_number: positive - @include number normalization divergence', () => {
	// Prettier value-parses SCSS @include and number-normalizes (.5s → 0.5s,
	// 1.50 → 1.5); tsv preserves the prelude verbatim. Same numeric-token count,
	// identical non-numeric skeleton → claim.
	const prettier = '<style>\n\t@include foo(transform, 0.5s ease);\n\t@include baz(1.5);\n</style>';
	const ours = '<style>\n\t@include foo(transform, .5s ease);\n\t@include baz(1.50);\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_scss_directive_number', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'css_scss_directive_number');
});

test('css_scss_directive_number: negative - dropped numeric value not claimed', () => {
	// Ours DROPS a numeric value (`100px` → `px`) inside an @include. The old
	// skeleton stripped digits/dots, so this compared skeleton-equal and was
	// masked. The numeric-token-count check (prettier has 1 number, ours has 0)
	// rejects this real content loss.
	const prettier = '<style>\n\t@include foo(width: 100px);\n</style>';
	const ours = '<style>\n\t@include foo(width: px);\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_scss_directive_number', ctx);
	assertEquals(match, null);
});

// ─── css_line_comment_freeze (positive + negatives) ────────────────────────

test('css_line_comment_freeze: positive - a `//` argument normalized, prettier frozen', () => {
	// Prettier's loose value tokenizer reads `//x,.10)` as a line comment, throws on the
	// unbalanced paren, and prints the value verbatim; tsv spaces the comma and gives the
	// number its leading zero. Same numeric-token count, identical skeleton → claim.
	const prettier = '<style>\n\ta {\n\t\tcolor: fn(//x,.10);\n\t}\n</style>';
	const ours = '<style>\n\ta {\n\t\tcolor: fn(//x, 0.1);\n\t}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('css_line_comment_freeze', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'css_line_comment_freeze');
});

test("css_line_comment_freeze: positive - the split-url prelude of prettier's own suite", () => {
	// `css/no-semicolon/url.css`: `ur⏎  l(//fonts…:400,400italic)` — prettier keeps the
	// author's line break and glued comma inside the frozen prelude; tsv collapses the
	// run and spaces the comma. A line-count change is still one whitespace-only hunk.
	const prettier = '@import ur\n  l(//fonts.fuz.dev/css?family=Open+Sans:400,400italic);\n';
	const ours = '@import ur l(//fonts.fuz.dev/css?family=Open+Sans:400, 400italic);\n';
	const ctx = make_context(ours, prettier, 'css');
	assertNotEquals(run_pattern('css_line_comment_freeze', ctx), null);
});

test('css_line_comment_freeze: negative - `//` inside url() is opaque on both sides', () => {
	// An unquoted `url(//…)` is one `<url-token>` for both formatters, so a `//` there
	// freezes nothing — a comma-spacing hunk inside it is some other divergence's.
	const prettier = '<style>\n\ta {\n\t\tcolor: url(//x,y);\n\t}\n</style>';
	const ours = '<style>\n\ta {\n\t\tcolor: url(//x, y);\n\t}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('css_line_comment_freeze', ctx), null);
});

test('css_line_comment_freeze: negative - `//` inside a string is content', () => {
	const prettier = "<style>\n\ta {\n\t\tcolor: fn('//x',.10);\n\t}\n</style>";
	const ours = "<style>\n\ta {\n\t\tcolor: fn('//x', 0.1);\n\t}\n</style>";
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('css_line_comment_freeze', ctx), null);
});

test('css_line_comment_freeze: negative - a dropped argument is not claimed', () => {
	// The content-preservation gate: ours drops `y` from the frozen list. The skeletons
	// differ, so the hunk stays unexplained.
	const prettier = '<style>\n\ta {\n\t\tcolor: fn(//x,y);\n\t}\n</style>';
	const ours = '<style>\n\ta {\n\t\tcolor: fn(//x);\n\t}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('css_line_comment_freeze', ctx), null);
});

test('css_line_comment_freeze: negative - a dropped number is not claimed', () => {
	const prettier = '<style>\n\ta {\n\t\tcolor: fn(//x,.10);\n\t}\n</style>';
	const ours = '<style>\n\ta {\n\t\tcolor: fn(//x, );\n\t}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	assertEquals(run_pattern('css_line_comment_freeze', ctx), null);
});

// ─── foreign_body_freeze (positive + unterminated-open negatives) ──────────

test('foreign_body_freeze: positive - a frozen <style> body tsv keeps verbatim', () => {
	// tsv emits the author's bytes for a lang it does not format at that position;
	// prettier restyles the body with its scss parser. Both hunk sides sit inside the
	// frozen region, so the hunk is claimed.
	const prettier = '<style lang="scss">\n\ta {\n\t\tcolor: red;\n\t}\n</style>';
	const ours = '<style lang="scss">\n\ta{color:red}\n</style>';
	const ctx = make_context(ours, prettier, 'svelte');
	const match = run_pattern('foreign_body_freeze', ctx);
	assertNotEquals(match, null);
	assertEquals(match!.pattern, 'foreign_body_freeze');
});

// An opening tag with no closing tag after it must open NO region. Clamping such a scan to
// the last line instead makes the region swallow the rest of the file, so an unrelated hunk
// below is claimed at `certain` confidence and a real divergence is filed as known. All
// three shapes below parse on both sides, so they genuinely reach the detector; the hunk in
// each is prettier's tag-dangling on a `<span>`, which is not this pattern's.
const UNTERMINATED_OPEN_HEADS: ReadonlyArray<readonly [string, string]> = [
	['inside a comment', '<!-- example: <style lang="less"> -->'],
	['inside an attribute value', '<div title="<script lang=\'coffee\'>">x</div>'],
	['on a self-closing template', '<template lang="pug" />']
];

for (const [where, head] of UNTERMINATED_OPEN_HEADS) {
	test(`foreign_body_freeze: negative - an unterminated open ${where} claims nothing`, () => {
		const prettier = `${head}\n<div>\n\t<span\n\t\t>a</span\n\t>\n</div>`;
		const ours = `${head}\n<div>\n\t<span>a</span>\n</div>`;
		const ctx = make_context(ours, prettier, 'svelte');
		assertEquals(run_pattern('foreign_body_freeze', ctx), null);
	});
}

// ─── hunk-scoped SAFETY vouching ───────────────────────────────────────────
//
// `safety_vouched` is deliberately stricter than `classification === 'all_explained'`:
// a SAFETY differential may only be excused by a pattern that declared it can change
// semantic char counts, AND only for the hunks that actually carry such a change.
// Before this, any pattern covering any hunk propped up the downgrade — on
// `prettier/tests/format/html/tags/tags.html` two unrelated whitespace hunks were
// load-bearing for a delta caused entirely by a third.

test('safety_vouched: a char-risky hunk claimed only by a NON-vouching pattern is not vouched', () => {
	// `comment_position` does not declare `may_alter_char_frequency` (it relocates a
	// comment, it does not add or drop content), so it cannot excuse a char delta.
	const prettier = '<div>\n\t<!-- c -->\n\t<span>a</span>\n</div>';
	const ours = '<div>\n\t<span>a</span>\n\t<!-- c -->\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const coverage = detect_divergences(ctx);
	// Whatever it claims, no vouching pattern exists here, so any char-risky hunk
	// leaves the coverage unvouched.
	if (coverage.char_risky_hunks.length > 0) {
		assertEquals(coverage.safety_vouched, false);
	}
});

test('safety_vouched: a whitespace-only hunk is never char-risky, so it need not vouch', () => {
	// Reflowing whitespace cannot move the semantic char count, so such a hunk is
	// excluded from the vouching requirement entirely — which is the whole point:
	// it can no longer prop up (or, by regressing, collapse) a SAFETY downgrade.
	const prettier = '<div>\n\t<span>a</span>\n</div>';
	const ours = '<div>\n  <span>a</span>\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const coverage = detect_divergences(ctx);
	assertEquals(coverage.char_risky_hunks, []);
});

test('safety_vouched: self_closing_nonvoid vouches for the hunk carrying its own char delta', () => {
	// `<i />` → `<i></i>` adds `<`, `/`, `>` and the tag name — a real char delta, and
	// exactly the tags.html case. The pattern declares `may_alter_char_frequency`, so
	// it may vouch for the hunk it claims.
	const prettier = '<div>\n\t<i class="x" />\n</div>';
	const ours = '<div>\n\t<i class="x"></i>\n</div>';
	const ctx = make_context(ours, prettier, 'svelte');
	const coverage = detect_divergences(ctx);
	assertEquals(coverage.char_risky_hunks.length > 0, true);
	assertEquals(coverage.safety_vouched, true);
});

test('may_alter_char_frequency: only deliberately-declared patterns may vouch', () => {
	// The declaration is a promise that the pattern's detect carries a
	// content-preservation proof. Keep the set small and reviewed — a new pattern is
	// safe by omission (the field defaults to false, so the gate fails CLOSED).
	const vouching = PATTERNS.filter((p) => p.may_alter_char_frequency)
		.map((p) => p.id)
		.sort();
	assertEquals(vouching, [
		'bom_strip',
		'comment_preserved',
		'css_line_comment_freeze',
		'css_scss_directive_number',
		'leading_zwnbsp',
		'self_closing_nonvoid'
	]);
});

// ─── corpus-derived detector gaps ─────────────────────────────────────────
//
// Minimal real hunks from the pinned corpus that a cataloged divergence produces but
// no detector claims, each beside the near miss the widened detector must still
// refuse. Positives grade the whole classifier, so a hunk left over fails them too.

/** The hunk indices the named pattern claims when the whole classifier runs. */
function claimed_by(ctx: DetectionContext, pattern_id: string): number[] {
	const coverage = detect_divergences(ctx);
	return coverage.matches
		.filter((m) => m.pattern === pattern_id)
		.flatMap((m) => m.hunk_indices)
		.sort((a, b) => a - b);
}

/** Assert the named pattern claims every hunk and the file classifies `all_explained`. */
function assert_claims_every_hunk(ctx: DetectionContext, pattern_id: string): void {
	assertEquals(ctx.hunks.length > 0, true);
	assertEquals(
		claimed_by(ctx, pattern_id),
		ctx.hunks.map((h) => h.index)
	);
	assertEquals(detect_divergences(ctx).classification, 'all_explained');
}

/** Assert no pattern claims anything: the near miss stays `unknown`. */
function assert_unclaimed(ctx: DetectionContext): void {
	assertEquals(ctx.hunks.length > 0, true);
	assertEquals(detect_divergences(ctx).classification, 'none_explained');
}

// ─── sole_param_object_type_hug ───────────────────────────────────────────
// conformance_prettier_ts.md §Hugged sole-parameter object type: prettier drops the
// group of a hugged sole parameter's object type, collapsing the authored expansion
// to one flat line; tsv keeps it.

test('sole_param_object_type_hug: positive - function-type property, authored expansion kept', () => {
	const prettier =
		"interface UseModelSelectorProps {\n\tonMessage: (message: { role: string; content: string; messageType: 'system' }) => void;\n\tonModelSwitch?: () => void;\n}\n";
	const ours =
		"interface UseModelSelectorProps {\n\tonMessage: (message: {\n\t\trole: string;\n\t\tcontent: string;\n\t\tmessageType: 'system';\n\t}) => void;\n\tonModelSwitch?: () => void;\n}\n";
	const source =
		'interface UseModelSelectorProps {\n  onMessage: (message: {\n    role: string;\n    content: string;\n    messageType: "system";\n  }) => void;\n  onModelSwitch?: () => void;\n}\n';
	assert_claims_every_hunk(
		make_context(ours, prettier, 'typescript', source),
		'sole_param_object_type_hug'
	);
});

test('sole_param_object_type_hug: positive - annotated object pattern, the break propagates into it', () => {
	const prettier =
		'export const ServiceContainerProvider = ({ children }: { children: React.ReactNode }) => {\n\treturn React.createElement(React.Fragment, null, children);\n};\n';
	const ours =
		'export const ServiceContainerProvider = ({\n\tchildren\n}: {\n\tchildren: React.ReactNode;\n}) => {\n\treturn React.createElement(React.Fragment, null, children);\n};\n';
	const source =
		'export const ServiceContainerProvider = ({\n  children,\n}: {\n  children: React.ReactNode;\n}) => {\n  return React.createElement(React.Fragment, null, children);\n};\n';
	assert_claims_every_hunk(
		make_context(ours, prettier, 'typescript', source),
		'sole_param_object_type_hug'
	);
});

test('sole_param_object_type_hug: positive - function type as one parameter of a longer list', () => {
	// The hug is the function TYPE's sole parameter; the outer list's other
	// parameters are outside it, and the trailing `,` belongs to the outer list.
	const prettier =
		"export function markProcessAsRunning(\n\ttoolCallId: string,\n\tonPartialOutput?: (params: { toolCallId: string; contextItems: any[] }) => void,\n\tcurrentOutput: string = ''\n): void {}\n";
	const ours =
		"export function markProcessAsRunning(\n\ttoolCallId: string,\n\tonPartialOutput?: (params: {\n\t\ttoolCallId: string;\n\t\tcontextItems: any[];\n\t}) => void,\n\tcurrentOutput: string = ''\n): void {}\n";
	const source =
		'export function markProcessAsRunning(\n  toolCallId: string,\n  onPartialOutput?: (params: {\n    toolCallId: string;\n    contextItems: any[];\n  }) => void,\n  currentOutput: string = "",\n): void {}\n';
	assert_claims_every_hunk(
		make_context(ours, prettier, 'typescript', source),
		'sole_param_object_type_hug'
	);
});

test('sole_param_object_type_hug: negative - the parameter is not sole', () => {
	// A second parameter means no hug, so prettier keeps the group and the authored
	// break — a flat prettier line here is not this divergence.
	const prettier =
		'interface P {\n\tonMessage: (message: { role: string; content: string }, id: number) => void;\n}\n';
	const ours =
		'interface P {\n\tonMessage: (message: {\n\t\trole: string;\n\t\tcontent: string;\n\t}, id: number) => void;\n}\n';
	const source =
		'interface P {\n  onMessage: (message: {\n    role: string;\n    content: string;\n  }, id: number) => void;\n}\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

test('sole_param_object_type_hug: negative - the source was flat (no authored expansion)', () => {
	// The divergence keeps an expansion the AUTHOR wrote; tsv expanding a flat
	// object type that fits is a tsv bug. The unrelated `options: {` object elsewhere
	// in the file must not stand in for the authored expansion: the source check is
	// anchored at the site (its first member key), not anywhere in the file.
	const cfg = 'const cfg = {\n\toptions: {\n\t\ta: 1\n\t}\n};\n';
	const prettier = `${cfg}interface P {\n\tonMessage: (options: { role: string; content: string; messageType: 'system' }) => void;\n}\n`;
	const ours = `${cfg}interface P {\n\tonMessage: (options: {\n\t\trole: string;\n\t\tcontent: string;\n\t\tmessageType: 'system';\n\t}) => void;\n}\n`;
	const source =
		"const cfg = {\n  options: {\n    a: 1\n  }\n};\ninterface P {\n  onMessage: (options: { role: string; content: string; messageType: 'system' }) => void;\n}\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

test('sole_param_object_type_hug: negative - ours lost a member', () => {
	const prettier =
		"interface P {\n\tonMessage: (message: { role: string; content: string; messageType: 'system' }) => void;\n}\n";
	const ours =
		'interface P {\n\tonMessage: (message: {\n\t\trole: string;\n\t\tcontent: string;\n\t}) => void;\n}\n';
	const source =
		"interface P {\n  onMessage: (message: {\n    role: string;\n    content: string;\n    messageType: 'system';\n  }) => void;\n}\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

// Near misses whose only loss is a separator or string content: SAFETY counts `,` and
// `;` as formatting characters and whitespace as nothing, so the content proof is the
// only thing standing between each of these tsv bugs and a `known` verdict.

test('sole_param_object_type_hug: negative - ours dropped a comma in a member type', () => {
	const prettier =
		'interface P {\n\tonX: (opts: { cb: (a: string, b: number) => void; id: string }) => void;\n}\n';
	const ours =
		'interface P {\n\tonX: (opts: {\n\t\tcb: (a: string b: number) => void;\n\t\tid: string;\n\t}) => void;\n}\n';
	const source =
		'interface P {\n  onX: (opts: {\n    cb: (a: string, b: number) => void;\n    id: string;\n  }) => void;\n}\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

test('sole_param_object_type_hug: negative - ours dropped a comma between pattern properties', () => {
	const prettier = 'export const F = ({ a, b }: { a: A; b: B }) => {\n\treturn a;\n};\n';
	const ours = 'export const F = ({\n\ta\n\tb\n}: {\n\ta: A;\n\tb: B;\n}) => {\n\treturn a;\n};\n';
	const source =
		'export const F = ({\n  a,\n  b,\n}: {\n  a: A;\n  b: B;\n}) => {\n  return a;\n};\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

test('sole_param_object_type_hug: negative - ours separates members with `,`', () => {
	const prettier = 'interface P {\n\tonX: (m: { kind: string; id: string }) => void;\n}\n';
	const ours =
		'interface P {\n\tonX: (m: {\n\t\tkind: string,\n\t\tid: string,\n\t}) => void;\n}\n';
	const source =
		'interface P {\n  onX: (m: {\n    kind: string;\n    id: string;\n  }) => void;\n}\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

test('sole_param_object_type_hug: negative - ours re-spaced a string literal type', () => {
	const prettier = "interface P {\n\tonX: (m: { kind: 'system prompt'; id: string }) => void;\n}\n";
	const ours =
		"interface P {\n\tonX: (m: {\n\t\tkind: 'systemprompt';\n\t\tid: string;\n\t}) => void;\n}\n";
	const source =
		"interface P {\n  onX: (m: {\n    kind: 'system prompt';\n    id: string;\n  }) => void;\n}\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

test('sole_param_object_type_hug: negative - flat site, same name and first key expanded elsewhere', () => {
	// An interface field and a function taking it share a name and first key all the
	// time; the interface's authored `options: {⏎ timeout` must not vouch for tsv
	// expanding the FLAT parameter type below it.
	const cfg = 'interface Cfg {\n\toptions: {\n\t\ttimeout: number;\n\t};\n}\n';
	const prettier = `${cfg}function f(options: { timeout: number; retries: number }) {}\n`;
	const ours = `${cfg}function f(options: {\n\ttimeout: number;\n\tretries: number;\n}) {}\n`;
	const source =
		'interface Cfg {\n  options: {\n    timeout: number;\n  };\n}\nfunction f(options: { timeout: number; retries: number }) {}\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

// ─── member_expression_call (source spells the chain across lines) ────────
// conformance_prettier_ts.md §Module path calls: prettier breaks `import.meta.resolve(…)`
// at the `.resolve` chain, tsv expands the call's arguments. The source here is
// prettier's own chain break, so `import.meta.resolve(` never appears in it whole.

test('member_expression_call: positive - source breaks the chain before `.resolve(`', () => {
	const prettier =
		"\tconst commonOverridePreset = import.meta\n\t\t.resolve('storybook/internal/core-server/presets/common-override-preset');\n\n\tlogger.step('Loading presets');\n";
	const ours =
		"\tconst commonOverridePreset = import.meta.resolve(\n\t\t'storybook/internal/core-server/presets/common-override-preset'\n\t);\n\n\tlogger.step('Loading presets');\n";
	const source =
		"  const commonOverridePreset = import.meta\n    .resolve('storybook/internal/core-server/presets/common-override-preset');\n\n  logger.step('Loading presets');\n";
	assert_claims_every_hunk(
		make_context(ours, prettier, 'typescript', source),
		'member_expression_call'
	);
});

test('member_expression_call: negative - chain-broken source, but ours holds no module path call', () => {
	const prettier = "\tconst p = import.meta\n\t\t.resolve('x');\n";
	const ours = "\tconst p = import.meta.url.concat(\n\t\t'x'\n\t);\n";
	const source = "  const p = import.meta\n    .resolve('x');\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

test('member_expression_call: negative - ours dropped an argument while re-wrapping', () => {
	// The layout is the cataloged one, but the `parent` argument is gone: the two
	// layouts of one call must hold the same tokens.
	const prettier =
		"\tconst p = import.meta\n\t\t.resolve('storybook/internal/core-server/presets/common-override-preset', parent);\n";
	const ours =
		"\tconst p = import.meta.resolve(\n\t\t'storybook/internal/core-server/presets/common-override-preset'\n\t);\n";
	const source =
		"  const p = import.meta\n    .resolve('storybook/internal/core-server/presets/common-override-preset', parent);\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

test('member_expression_call: negative - ours re-spaced a string argument', () => {
	// Whitespace inside a string is content: the two layouts must agree on it.
	const prettier = "\tconst f = import.meta\n\t\t.resolve('./my file.js', parent);\n";
	const ours = "\tconst f = import.meta.resolve(\n\t\t'./myfile.js',\n\t\tparent\n\t);\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', prettier));
});

test('member_expression_call: positive - the string argument kept (control)', () => {
	const prettier = "\tconst f = import.meta\n\t\t.resolve('./my file.js', parent);\n";
	const ours = "\tconst f = import.meta.resolve(\n\t\t'./my file.js',\n\t\tparent\n\t);\n";
	assert_claims_every_hunk(
		make_context(ours, prettier, 'typescript', prettier),
		'member_expression_call'
	);
});

// ─── template_embedded_verbatim (opener outside the hunk) ─────────────────
// conformance_prettier_ts.md §Embedded languages kept verbatim: prettier re-indents an
// embedded `css` body; tsv keeps it as authored. When only the body's indentation
// moves, the `css`` opener sits in the context above the hunk.

test('template_embedded_verbatim: positive - css body re-indented, opener above the hunk', () => {
	const prettier =
		'const inlineGlow: SerializedStyles = css`\n\tanimation: ${glow} 1.5s ease-in-out infinite;\n\tcolor: transparent;\n\tcursor: progress;\n`;\n';
	const ours =
		'const inlineGlow: SerializedStyles = css`\n  animation: ${glow} 1.5s ease-in-out infinite;\n  color: transparent;\n  cursor: progress;\n`;\n';
	assert_claims_every_hunk(
		make_context(ours, prettier, 'typescript', ours),
		'template_embedded_verbatim'
	);
});

test('template_embedded_verbatim: positive - nested css blocks, several hunks under one opener', () => {
	const prettier =
		'const hoverable: SerializedStyles = css`\n\ttransition: all 150ms ease-out;\n\ttransform: translate3d(0, 0, 0);\n\n\t&:hover {\n\t\ttransform: translate3d(0, -2px, 0);\n\t}\n\n\t&:active {\n\t\ttransform: translate3d(0, 0, 0);\n\t}\n`;\n';
	const ours =
		'const hoverable: SerializedStyles = css`\n  transition: all 150ms ease-out;\n  transform: translate3d(0, 0, 0);\n\n  &:hover {\n    transform: translate3d(0, -2px, 0);\n  }\n\n  &:active {\n    transform: translate3d(0, 0, 0);\n  }\n`;\n';
	const ctx = make_context(ours, prettier, 'typescript', ours);
	assertEquals(ctx.hunks.length > 1, true);
	assert_claims_every_hunk(ctx, 'template_embedded_verbatim');
});

test('template_embedded_verbatim: negative - re-indented body under a non-embed tag', () => {
	const prettier = 'const q = sql`\n\tSELECT 1\n\tFROM t\n`;\n';
	const ours = 'const q = sql`\n  SELECT 1\n  FROM t\n`;\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('template_embedded_verbatim: negative - the css template closed above the hunk', () => {
	const prettier = 'const a = css`\n  color: red;\n`;\nconst b = {\n\tx: 1\n};\n';
	const ours = 'const a = css`\n  color: red;\n`;\nconst b = {\n  x: 1\n};\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('template_embedded_verbatim: negative - css body lost a declaration', () => {
	const prettier =
		'const inlineGlow = css`\n\tanimation: ${glow} 1.5s ease-in-out infinite;\n\tcolor: transparent;\n\tcursor: progress;\n`;\n';
	const ours =
		'const inlineGlow = css`\n  animation: ${glow} 1.5s ease-in-out infinite;\n  color: transparent;\n`;\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('template_embedded_verbatim: negative - ours re-spaced the css body (whitespace only)', () => {
	// Quasi whitespace is string CONTENT, so a non-whitespace comparison cannot see it.
	// tsv keeps the body byte for byte, so an ours body line the source does not hold
	// is a tsv bug even when only spaces moved.
	const prettier = 'const glow = css`\n\tcolor: red;\n\tcursor: progress;\n`;\n';
	const ours = 'const glow = css`\n  color:  red;\n  cursor: progress;\n`;\n';
	const source = 'const glow = css`\n  color: red;\n  cursor: progress;\n`;\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

// Whole-template near misses: a blank or whitespace-only body line is string content too,
// and every line of it exists somewhere in the source, so only the whole quasi string,
// compared to a source template's, sees it move. One-line interpolation code is graded
// byte for byte against prettier's, since the hunk's content check cannot see its spaces.

const css_blank_source = 'const s = css`\n  color: red;\n\n  cursor: progress;\n`;\n';
const css_blank_prettier = 'const s = css`\n\tcolor: red;\n\n\tcursor: progress;\n`;\n';

test('template_embedded_verbatim: negative - ours dropped a blank body line', () => {
	const ours = 'const s = css`\n  color: red;\n  cursor: progress;\n`;\n';
	assert_unclaimed(make_context(ours, css_blank_prettier, 'typescript', css_blank_source));
});

test('template_embedded_verbatim: negative - ours duplicated a blank body line', () => {
	const ours = 'const s = css`\n  color: red;\n\n\n  cursor: progress;\n`;\n';
	assert_unclaimed(make_context(ours, css_blank_prettier, 'typescript', css_blank_source));
});

test('template_embedded_verbatim: negative - ours emptied a whitespace-only body line', () => {
	const ours = css_blank_source;
	const source = 'const s = css`\n  color: red;\n  \n  cursor: progress;\n`;\n';
	assert_unclaimed(make_context(ours, css_blank_prettier, 'typescript', source));
});

test('template_embedded_verbatim: negative - ours re-spaced a one-line interpolation', () => {
	const prettier = 'const s = css`\n\twidth: ${a + b}px;\n\tcursor: progress;\n`;\n';
	const ours = 'const s = css`\n  width: ${a+b}px;\n  cursor: progress;\n`;\n';
	const source = 'const s = css`\n  width: ${a + b}px;\n  cursor: progress;\n`;\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

// Interpolations re-laid across lines are graded too: line by line after trimming when
// both sides span lines, so a re-spaced string or a dropped blank inside the code shows.

const css_arrow_source =
	"const a = css`\n  color: ${(p) =>\n    p.on ? 'a  b' : 'c'};\n  cursor: progress;\n`;\n";
const css_arrow_prettier =
	"const a = css`\n\tcolor: ${(p) =>\n\t\tp.on ? 'a  b' : 'c'};\n\tcursor: progress;\n`;\n";

test('template_embedded_verbatim: positive - a multi-line interpolation kept (control)', () => {
	assert_claims_every_hunk(
		make_context(css_arrow_source, css_arrow_prettier, 'typescript', css_arrow_source),
		'template_embedded_verbatim'
	);
});

test('template_embedded_verbatim: negative - a string re-spaced in a multi-line interpolation', () => {
	const ours =
		"const a = css`\n  color: ${(p) =>\n    p.on ? 'a b' : 'c'};\n  cursor: progress;\n`;\n";
	assert_unclaimed(make_context(ours, css_arrow_prettier, 'typescript', css_arrow_source));
});

test('template_embedded_verbatim: negative - a blank dropped in a multi-line interpolation', () => {
	const source =
		'const a = css`\n  color: ${(p) => {\n    const x = 1;\n\n    return x;\n  }};\n  cursor: progress;\n`;\n';
	const prettier =
		'const a = css`\n\tcolor: ${(p) => {\n\t\tconst x = 1;\n\n\t\treturn x;\n\t}};\n\tcursor: progress;\n`;\n';
	const ours =
		'const a = css`\n  color: ${(p) => {\n    const x = 1;\n    return x;\n  }};\n  cursor: progress;\n`;\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

// A template's CLOSER can read like a tag (`` `${name}.css` ``): it must never open a
// body, or the code below it would be vouched as verbatim quasi text.

test('template_embedded_verbatim: negative - a closer ending `.css`, code re-indented', () => {
	const prettier = 'const file = `${name}.css`;\nfunction f() {\n\treturn 1;\n}\nconst t = `x`;\n';
	const ours = 'const file = `${name}.css`;\nfunction f() {\n  return 1;\n}\nconst t = `x`;\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('template_embedded_verbatim: negative - a closer ending `/index.html`, code re-indented', () => {
	const prettier = 'const page = `${dir}/index.html`;\nif (a) {\n\tgo(a);\n}\nlog(`done`);\n';
	const ours = 'const page = `${dir}/index.html`;\nif (a) {\n  go(a);\n}\nlog(`done`);\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('template_embedded_verbatim: negative - a closer ending `.css`, code re-spaced', () => {
	const prettier = 'const file = `${name}.css`;\nconst x = a + b;\nconst t = `x`;\n';
	const ours = 'const file = `${name}.css`;\nconst x = a+b;\nconst t = `x`;\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('template_embedded_verbatim: negative - the closer line re-spaced after the `', () => {
	const prettier = 'const a = css`\n\tcolor: red;\n` + suffix;\n';
	const ours = 'const a = css`\n  color: red;\n`+ suffix;\n';
	const source = 'const a = css`\n  color: red;\n` + suffix;\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

// The source template that vouches for ours' must be ITS OWN (same ordinal, same tag),
// never a sibling whose quasi text happens to equal ours'.

test('template_embedded_verbatim: partial - a same-tag sibling cannot vouch a dropped blank', () => {
	const source =
		'const a = css`\n  color: red;\n\n  cursor: progress;\n`;\nconst b = css`\n  color: red;\n  cursor: progress;\n`;\n';
	const prettier =
		'const a = css`\n\tcolor: red;\n\n\tcursor: progress;\n`;\nconst b = css`\n\tcolor: red;\n\tcursor: progress;\n`;\n';
	const ours =
		'const a = css`\n  color: red;\n  cursor: progress;\n`;\nconst b = css`\n  color: red;\n  cursor: progress;\n`;\n';
	const ctx = make_context(ours, prettier, 'typescript', source);
	assertEquals(ctx.hunks.length, 2);
	assertEquals(claimed_by(ctx, 'template_embedded_verbatim'), [1]);
	assertEquals(detect_divergences(ctx).classification, 'partial');
});

test('template_embedded_verbatim: partial - an html sibling cannot vouch a css template', () => {
	const source = 'const a = css`\n  x\n\n  y\n`;\nconst b = html`\n  x\n  y\n`;\n';
	const prettier = 'const a = css`\n\tx\n\n\ty\n`;\nconst b = html`\n\tx\n\ty\n`;\n';
	const ours = 'const a = css`\n  x\n  y\n`;\nconst b = html`\n  x\n  y\n`;\n';
	const ctx = make_context(ours, prettier, 'typescript', source);
	assertEquals(ctx.hunks.length, 2);
	assertEquals(claimed_by(ctx, 'template_embedded_verbatim'), [1]);
	assertEquals(detect_divergences(ctx).classification, 'partial');
});

// ─── template_literal_width (glued `}` in a template literal type) ────────
// conformance_prettier_ts.md §Template-literal types: tsv breaks after `${` with `}` on its
// own line. For a union the author wrote with a line break inside it (here a leading
// `|`), prettier breaks after `${` too and glues `}` to the last member, so only the `}`
// line differs.

test('template_literal_width: positive - type interpolation closes on its own line, prettier glues `}`', () => {
	const head =
		"\tname: `${string} ${`v${number}` | 'Latest' | 'Prerelease'} (${'Webpack' | 'Vite' | 'RsBuild'} | ${";
	const prettier = `type BaseTemplates = Template & {\n${head}\n\t\t'JavaScript' | 'TypeScript'})\`;\n};\n`;
	const ours = `type BaseTemplates = Template & {\n${head}\n\t\t'JavaScript' | 'TypeScript'\n\t})\`;\n};\n`;
	const source =
		"type BaseTemplates = Template & {\n  name: `${string} ${`v${number}` | 'Latest' | 'Prerelease'} (${'Webpack' | 'Vite' | 'RsBuild'} | ${\n    | 'JavaScript'\n    | 'TypeScript'})`;\n};\n";
	assert_claims_every_hunk(
		make_context(ours, prettier, 'typescript', source),
		'template_literal_width'
	);
});

test('template_literal_width: negative - the same `}` shape in a VALUE template (not a type)', () => {
	// A value-position interpolation that is not a member/identifier/binary keeps
	// `${`…`}` hugged in both formatters; tsv dropping `}` to its own line there
	// is a bug, not the template-literal-type divergence.
	const head =
		"\tname: `${string} ${`v${number}` | 'Latest' | 'Prerelease'} (${'Webpack' | 'Vite' | 'RsBuild'} | ${";
	const prettier = `const baseTemplates = {\n${head}\n\t\tlabel('JavaScript', 'TypeScript')})\`\n};\n`;
	const ours = `const baseTemplates = {\n${head}\n\t\tlabel('JavaScript', 'TypeScript')\n\t})\`\n};\n`;
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('template_literal_width: negative - the flat interpolation would fit', () => {
	// `${'JavaScript' | 'TypeScript'})` fits after this short head, so there is no width
	// reason for tsv's break — a short-line `}` relocation is a bug.
	const prettier = "type T = {\n\tname: `(${\n\t\t'JavaScript' | 'TypeScript'})`;\n};\n";
	const ours = "type T = {\n\tname: `(${\n\t\t'JavaScript' | 'TypeScript'\n\t})`;\n};\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('template_literal_width: negative - the relocated `}` line lost a member', () => {
	const head =
		"\tname: `${string} ${`v${number}` | 'Latest' | 'Prerelease'} (${'Webpack' | 'Vite' | 'RsBuild'} | ${";
	const prettier = `type BaseTemplates = Template & {\n${head}\n\t\t'JavaScript' | 'TypeScript'})\`;\n};\n`;
	const ours = `type BaseTemplates = Template & {\n${head}\n\t\t'JavaScript'\n\t})\`;\n};\n`;
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('template_literal_width: negative - a `}` then text then a backtick is not a template break', () => {
	// The glued-`}` case reads its own wider `}…\`` marker; the shared Case 1 marker
	// stays `}\`` exactly. Widened, Case 1 would claim this ordinary over-break of a
	// line that fits (a prettier line over 80, ours `}), \`…` on its own line).
	const prettier =
		'\tassert.equal(compute({ alpha: 1, beta: 2 }), `the computed value ${name} should match`);\n';
	const ours =
		'\tassert.equal(compute({\n\t\talpha: 1,\n\t\tbeta: 2\n\t}), `the computed value ${name} should match`);\n';
	assertEquals(visual_width(prettier.trimEnd()) > 80, true);
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

// ─── jest_each_table ──────────────────────────────────────────────────────
// conformance_prettier_ts.md §jest-each tables: prettier re-aligns (and re-indents) a
// `describe`/`it`/`test` `.each` table; tsv keeps the quasi text as authored.

test('jest_each_table: positive - table re-indented, tag above the hunk', () => {
	const prettier =
		"\tit.each`\n\t\tlanguage        | exists          | expected\n\t\t${'javascript'} | ${['js', 'ts']} | ${'/js'}\n\t\t${'typescript'} | ${[]}           | ${''}\n\t`(\n\t\t`should copy $expected`,\n\t\tasync ({ language, exists, expected }) => {}\n\t);\n";
	const ours =
		"\tit.each`\n    language        | exists          | expected\n    ${'javascript'} | ${['js', 'ts']} | ${'/js'}\n    ${'typescript'} | ${[]}           | ${''}\n  `(\n\t\t`should copy $expected`,\n\t\tasync ({ language, exists, expected }) => {}\n\t);\n";
	assert_claims_every_hunk(make_context(ours, prettier, 'typescript', ours), 'jest_each_table');
});

test('jest_each_table: positive - table cells re-padded to their column', () => {
	const prettier =
		"test.each`\n\ta      | b      | expected\n\t${1}   | ${2}   | ${3}\n\t${100} | ${200} | ${300}\n`('adds $a + $b', ({ a, b, expected }) => {\n\texpect(a + b).toBe(expected);\n});\n";
	const ours =
		"test.each`\n\ta | b | expected\n\t${1} | ${2} | ${3}\n\t${100} | ${200} | ${300}\n`('adds $a + $b', ({ a, b, expected }) => {\n\texpect(a + b).toBe(expected);\n});\n";
	assert_claims_every_hunk(make_context(ours, prettier, 'typescript', ours), 'jest_each_table');
});

test('jest_each_table: negative - an `.each` tag prettier does not treat as jest', () => {
	const prettier = 'table.each`\n\ta    | b\n\t${1} | ${2}\n`(run);\n';
	const ours = 'table.each`\n\ta | b\n\t${1} | ${2}\n`(run);\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('jest_each_table: negative - a cell changed, not a re-alignment', () => {
	const prettier =
		"test.each`\n\ta      | b      | expected\n\t${1}   | ${2}   | ${3}\n\t${100} | ${200} | ${300}\n`('adds', fn);\n";
	const ours =
		"test.each`\n\ta | b | expected\n\t${1} | ${2} | ${3}\n\t${100} | ${200} | ${30}\n`('adds', fn);\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('jest_each_table: negative - re-indent in the callback after the table closed', () => {
	const prettier =
		"describe.each`\n\ta    | b\n\t${1} | ${2}\n`('$a', ({ a, b }) => {\n\texpect(a).toBe(b);\n});\n";
	const ours =
		"describe.each`\n\ta    | b\n\t${1} | ${2}\n`('$a', ({ a, b }) => {\n  expect(a).toBe(b);\n});\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('jest_each_table: negative - a member `.describe.each` is not a jest table', () => {
	// Prettier's `isJestEachTemplateLiteral` wants an Identifier object (`describe`, or
	// `describe.only`), so `foo.describe.each` is an ordinary tagged template to it.
	const prettier = 'foo.describe.each`\n\ta    | b\n\t${1} | ${2}\n`(run);\n';
	const ours = 'foo.describe.each`\n\ta | b\n\t${1} | ${2}\n`(run);\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('jest_each_table: negative - ours re-spaced the table (whitespace only)', () => {
	// The quasi is verbatim in tsv, so an ours table line the source does not hold is a
	// tsv bug, even when prettier's re-alignment leaves the non-whitespace text equal.
	const prettier = "describe.each`\n\ta    | b\n\t${1} | ${2}\n`('$a', fn);\n";
	const ours = "describe.each`\n\ta | b\n\t${1}  |  ${2}\n`('$a', fn);\n";
	const source = "describe.each`\n\ta | b\n\t${1} | ${2}\n`('$a', fn);\n";
	assert_unclaimed(make_context(ours, prettier, 'typescript', source));
});

const jest_blank_source =
	"describe('x', () => {\n  it.each`\n    a    | b\n    ${1} | ${2}\n\n    ${3} | ${4}\n  `('t', () => {});\n});\n";
const jest_blank_prettier =
	"describe('x', () => {\n\tit.each`\n\t\ta    | b\n\t\t${1} | ${2}\n\n\t\t${3} | ${4}\n\t`('t', () => {});\n});\n";

test('jest_each_table: negative - ours dropped a blank table line', () => {
	const ours =
		"describe('x', () => {\n\tit.each`\n    a    | b\n    ${1} | ${2}\n    ${3} | ${4}\n  `('t', () => {});\n});\n";
	assert_unclaimed(make_context(ours, jest_blank_prettier, 'typescript', jest_blank_source));
});

test('jest_each_table: negative - ours re-spaced a cell interpolation', () => {
	const ours =
		"describe('x', () => {\n\tit.each`\n    a    | b\n    ${ 1 } | ${2}\n\n    ${3} | ${4}\n  `('t', () => {});\n});\n";
	assert_unclaimed(make_context(ours, jest_blank_prettier, 'typescript', jest_blank_source));
});

test('jest_each_table: positive - the blank-line table kept verbatim (control)', () => {
	// The near misses above, without the bug: the table as authored is claimed.
	const ours =
		"describe('x', () => {\n\tit.each`\n    a    | b\n    ${1} | ${2}\n\n    ${3} | ${4}\n  `('t', () => {});\n});\n";
	assert_claims_every_hunk(
		make_context(ours, jest_blank_prettier, 'typescript', jest_blank_source),
		'jest_each_table'
	);
});

test('jest_each_table: positive - the opener line itself changed (prettier suite jest-each.js)', () => {
	// The table starts on the tag's line; prettier moves it to the next line, so the
	// opener is in the hunk on both sides. The second table's interpolation breaks
	// across lines, which only the interpolation's own continuation lines may do.
	const prettier =
		'describe.each`\n\ta    | b    | expected\n\t${1} | ${1} | ${2}\n\t${1} | ${2} | ${3}\n\t${2} | ${1} | ${3}\n`;\n\n// an example to demo multiline quasi\ndescribe.each`\n\ta    | b    | expected\n\t${11111111111} | ${a()\n\t\t.b((x) => x)\n\t\t.c()\n\t\t.d()} | ${2}\n\t${1} | ${2} | ${3}\n\t${2} | ${1} | ${3}\n`;\n';
	const ours =
		'describe.each`a    | b    | expected\n${1} | ${1} | ${2}\n${1} | ${2} | ${3}\n${2} | ${1} | ${3}`;\n\n// an example to demo multiline quasi\ndescribe.each`a    | b    | expected\n${11111111111} | ${a()\n\t.b((x) => x)\n\t.c()\n\t.d()} | ${2}\n${1} | ${2} | ${3}\n${2} | ${1} | ${3}`;\n';
	const source =
		'describe.each`a    | b    | expected\n${1} | ${1} | ${2}\n${1} | ${2} | ${3}\n${2} | ${1} | ${3}`\n\n// an example to demo multiline quasi\ndescribe.each`a    | b    | expected\n${11111111111} | ${a().b(x => x).c().d()} | ${2}\n${1} | ${2} | ${3}\n${2} | ${1} | ${3}`\n';
	assert_claims_every_hunk(make_context(ours, prettier, 'typescript', source), 'jest_each_table');
});

test('jest_each_table: negative - a closer ending `test.each`, code re-indented', () => {
	const prettier = 'const s = `run test.each`;\nfunction f() {\n\treturn 1;\n}\nconst t = `x`;\n';
	const ours = 'const s = `run test.each`;\nfunction f() {\n  return 1;\n}\nconst t = `x`;\n';
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

// ─── curried_callee_callback_hug ──────────────────────────────────────────
// conformance_prettier_ts.md §Curried-callee callback signature: prettier keeps a sole
// block-bodied arrow hugged to a curried callee's `(` and breaks its parameters; tsv
// breaks the argument out, the signature on one line, the body one level deeper.

test('curried_callee_callback_hug: positive - typed signature, re-indented body (Storybook tree.ts)', () => {
	const prettier = [
		'export const getDescendantIds = memoize(1000)((',
		'\tdata: IndexHash,',
		'\tid: string,',
		'\tskipLeafs: boolean',
		'): string[] => {',
		'\tconst entry = data[id];',
		"\tif (!entry || !('children' in entry) || !entry.children) {",
		'\t\treturn [];',
		'\t}',
		'\treturn entry.children.reduce((acc, childId) => {',
		'\t\tconst child = data[childId];',
		'',
		"\t\tif (!child || (skipLeafs && (child.type === 'story' || child.type === 'docs'))) {",
		'\t\t\treturn acc;',
		'\t\t}',
		'\t\tacc.push(childId, ...getDescendantIds(data, childId, skipLeafs));',
		'\t\treturn acc;',
		'\t}, [] as string[]);',
		'});',
		'',
		'export function getPath(item: Item): string[] {}',
		''
	].join('\n');
	const ours = [
		'export const getDescendantIds = memoize(1000)(',
		'\t(data: IndexHash, id: string, skipLeafs: boolean): string[] => {',
		'\t\tconst entry = data[id];',
		"\t\tif (!entry || !('children' in entry) || !entry.children) {",
		'\t\t\treturn [];',
		'\t\t}',
		'\t\treturn entry.children.reduce((acc, childId) => {',
		'\t\t\tconst child = data[childId];',
		'',
		"\t\t\tif (!child || (skipLeafs && (child.type === 'story' || child.type === 'docs'))) {",
		'\t\t\t\treturn acc;',
		'\t\t\t}',
		'\t\t\tacc.push(childId, ...getDescendantIds(data, childId, skipLeafs));',
		'\t\t\treturn acc;',
		'\t\t}, [] as string[]);',
		'\t}',
		');',
		'',
		'export function getPath(item: Item): string[] {}',
		''
	].join('\n');
	const ctx = make_context(ours, prettier, 'typescript', prettier.replaceAll('\t', '  '));
	assertEquals(ctx.hunks.length > 1, true);
	assert_claims_every_hunk(ctx, 'curried_callee_callback_hug');
});

test('curried_callee_callback_hug: positive - two callbacks, untyped and typed (Storybook router/utils.ts)', () => {
	const prettier = [
		'export const parsePath: (path: string | undefined) => StoryData = memoize(1000)((',
		'\tpath: string | undefined | null',
		') => {',
		'\tconst result: StoryData = {',
		'\t\tviewMode: undefined',
		'\t};',
		'',
		'\tif (path) {',
		"\t\tresult.viewMode = 'review';",
		'\t}',
		'\treturn result;',
		'});',
		'',
		'type Match = { path: string };',
		'',
		'export const getMatch = memoize(1000)((',
		'\tcurrent: string,',
		'\ttarget: string | RegExp,',
		'\tstartsWith = true',
		'): Match | null => {',
		'\tif (startsWith) {',
		"\t\tif (typeof target !== 'string') {",
		"\t\t\tthrow new Error('startsWith only works with string targets');",
		'\t\t}',
		'\t\tconst startsWithTarget = current && current.startsWith(target);',
		'\t\tif (startsWithTarget) {',
		'\t\t\treturn { path: current };',
		'\t\t}',
		'',
		'\t\treturn null;',
		'\t}',
		'',
		"\tconst currentIsTarget = typeof target === 'string' && current === target;",
		'\tconst matchTarget = current && target && current.match(target);',
		'',
		'\tif (currentIsTarget || matchTarget) {',
		'\t\treturn { path: current };',
		'\t}',
		'',
		'\treturn null;',
		'});',
		''
	].join('\n');
	const ours = [
		'export const parsePath: (path: string | undefined) => StoryData = memoize(1000)(',
		'\t(path: string | undefined | null) => {',
		'\t\tconst result: StoryData = {',
		'\t\t\tviewMode: undefined',
		'\t\t};',
		'',
		'\t\tif (path) {',
		"\t\t\tresult.viewMode = 'review';",
		'\t\t}',
		'\t\treturn result;',
		'\t}',
		');',
		'',
		'type Match = { path: string };',
		'',
		'export const getMatch = memoize(1000)(',
		'\t(current: string, target: string | RegExp, startsWith = true): Match | null => {',
		'\t\tif (startsWith) {',
		"\t\t\tif (typeof target !== 'string') {",
		"\t\t\t\tthrow new Error('startsWith only works with string targets');",
		'\t\t\t}',
		'\t\t\tconst startsWithTarget = current && current.startsWith(target);',
		'\t\t\tif (startsWithTarget) {',
		'\t\t\t\treturn { path: current };',
		'\t\t\t}',
		'',
		'\t\t\treturn null;',
		'\t\t}',
		'',
		"\t\tconst currentIsTarget = typeof target === 'string' && current === target;",
		'\t\tconst matchTarget = current && target && current.match(target);',
		'',
		'\t\tif (currentIsTarget || matchTarget) {',
		'\t\t\treturn { path: current };',
		'\t\t}',
		'',
		'\t\treturn null;',
		'\t}',
		');',
		''
	].join('\n');
	const ctx = make_context(ours, prettier, 'typescript', prettier.replaceAll('\t', '  '));
	assertEquals(ctx.hunks.length > 2, true);
	assert_claims_every_hunk(ctx, 'curried_callee_callback_hug');
});

test('curried_callee_callback_hug: positive - a signature too wide for its own line, under a broken inner list', () => {
	// The inner call takes more arguments than the outer one, so both formatters break the
	// inner list first; ours then breaks the signature on a line of its own, each line
	// prettier's one level deeper.
	const prettier = [
		'const aaaaaaaa = memoize(',
		'\t1000,',
		'\ta',
		')((',
		'\tbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb: B,',
		'\tccccccccccccccccccccccccc: string,',
		'\td: boolean',
		'): string[] => {',
		'\treturn [c];',
		'});',
		''
	].join('\n');
	const ours = [
		'const aaaaaaaa = memoize(',
		'\t1000,',
		'\ta',
		')(',
		'\t(',
		'\t\tbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb: B,',
		'\t\tccccccccccccccccccccccccc: string,',
		'\t\td: boolean',
		'\t): string[] => {',
		'\t\treturn [c];',
		'\t}',
		');',
		''
	].join('\n');
	assert_claims_every_hunk(
		make_context(ours, prettier, 'typescript', prettier),
		'curried_callee_callback_hug'
	);
});

test('curried_callee_callback_hug: negative - a broken signature that fits on a line of its own', () => {
	// Ours breaks a signature only when it overflows its own line; one that fits there
	// broken anyway is not this divergence.
	const prettier = [
		'const aaaaaaaa = memoize(',
		'\t1000,',
		'\ta',
		')((',
		'\tb: B,',
		'\tc: string',
		'): string[] => {',
		'\treturn [c];',
		'});',
		''
	].join('\n');
	const ours = [
		'const aaaaaaaa = memoize(',
		'\t1000,',
		'\ta',
		')(',
		'\t(',
		'\t\tb: B,',
		'\t\tc: string',
		'\t): string[] => {',
		'\t\treturn [c];',
		'\t}',
		');',
		''
	].join('\n');
	assert_unclaimed(make_context(ours, prettier, 'typescript', prettier));
});

test('curried_callee_callback_hug: negative - a plain (non-curried) callee', () => {
	// Prettier's exemption is for a curried callee alone; under a plain callee it breaks
	// every argument out like tsv, so this pair is not the divergence.
	const prettier = [
		'export const getDescendantIdentifiers = memoizeEverything((',
		'\tdata: IndexHash,',
		'\tidentifier: string',
		'): string[] => {',
		'\treturn [identifier];',
		'});',
		''
	].join('\n');
	const ours = [
		'export const getDescendantIdentifiers = memoizeEverything(',
		'\t(data: IndexHash, identifier: string): string[] => {',
		'\t\treturn [identifier];',
		'\t}',
		');',
		''
	].join('\n');
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});

test('curried_callee_callback_hug: negative - a curried call whose body also lost a statement', () => {
	// The header and signature have the divergence's shape, but the body is not the
	// prettier body one level deeper — a tsv change inside it must not ride along.
	const prettier = [
		'export const getDescendantIdentifiers = memoize(1000)((',
		'\tdata: IndexHash,',
		'\tidentifier: string',
		'): string[] => {',
		'\tconst entry = data[identifier];',
		'\treturn [identifier];',
		'});',
		''
	].join('\n');
	const ours = [
		'export const getDescendantIdentifiers = memoize(1000)(',
		'\t(data: IndexHash, identifier: string): string[] => {',
		'\t\treturn [identifier];',
		'\t}',
		');',
		''
	].join('\n');
	assert_unclaimed(make_context(ours, prettier, 'typescript', ours));
});
