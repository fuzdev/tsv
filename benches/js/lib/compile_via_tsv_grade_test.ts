/**
 * Tests for the parse-swap check's verdicts (`compile_via_tsv_grade.ts`). Dependency-free, so
 * it gates in `npm run test:node`.
 */

import assert from 'node:assert';
import { test } from 'vitest';

import {
	type CompileOutcome,
	classify_pair,
	FINDINGS,
	is_graded,
	resolve_js_differs,
	VERDICTS,
	warnings_differ
} from './compile_via_tsv_grade.ts';

const ok = (
	js: string,
	css: string | null = null,
	warnings: string[] = [],
	runes = true
): CompileOutcome => ({
	ok: true,
	runes,
	js,
	css,
	warnings
});
const fail = (code: string | null, crash = false): CompileOutcome => ({
	ok: false,
	code,
	message: 'm',
	crash
});

test('identical output on both sides is identical', () => {
	assert.strictEqual(classify_pair(ok('a', 'c'), ok('a', 'c')), 'identical');
});

test('a JS byte difference goes to the canonical comparison', () => {
	assert.strictEqual(classify_pair(ok('a'), ok('b')), 'js_differs');
});

test('a CSS difference outranks a JS one, since nothing canonicalizes CSS', () => {
	assert.strictEqual(classify_pair(ok('a', 'x'), ok('b', 'y')), 'css_differs');
	assert.strictEqual(classify_pair(ok('a', 'x'), ok('a', null)), 'css_differs');
});

test('a mode inferred differently is a finding though the output is the same', () => {
	assert.strictEqual(classify_pair(ok('a'), ok('a', null, [], false)), 'mode_differs');
	assert.strictEqual(classify_pair(ok('a', null, [], false), ok('a')), 'mode_differs');
	assert.strictEqual(
		classify_pair(ok('a', null, [], false), ok('a', null, [], false)),
		'identical'
	);
	assert.ok(FINDINGS.has('mode_differs'));
});

test('one side failing names which', () => {
	assert.strictEqual(classify_pair(ok('a'), fail('js_parse_error')), 'swapped_fails');
	assert.strictEqual(classify_pair(fail('attribute_duplicate'), ok('a')), 'stock_fails');
	assert.strictEqual(classify_pair(fail('x'), fail('js_parse_error')), 'both_fail');
	assert.strictEqual(classify_pair(fail('x'), fail('x')), 'both_fail');
});

test("both failing past tsv's parse with another code is a finding", () => {
	assert.strictEqual(classify_pair(fail('x'), fail('y')), 'both_fail_differently');
	assert.strictEqual(classify_pair(fail(null), fail('y')), 'both_fail_differently');
	assert.ok(FINDINGS.has('both_fail_differently'));
});

test('a crash on the swapped side is a panic whatever stock did', () => {
	assert.strictEqual(classify_pair(ok('a'), fail(null, true)), 'panic');
	assert.strictEqual(classify_pair(fail('x'), fail(null, true)), 'panic');
});

test('the canonical reply resolves a JS difference', () => {
	assert.strictEqual(resolve_js_differs({ parity: 'exact' }), 'cosmetic');
	assert.strictEqual(resolve_js_differs({ parity: 'comment_position' }), 'cosmetic');
	assert.strictEqual(resolve_js_differs({ parity: 'divergent', left: 'a', right: 'b' }), 'differs');
	assert.strictEqual(resolve_js_differs({ error: 'the right side: …' }), 'differs');
	assert.strictEqual(resolve_js_differs({ panic: 'p' }), 'differs');
});

test('every finding is a verdict, and agreement never is a finding', () => {
	for (const f of FINDINGS) assert.ok(VERDICTS.includes(f));
	for (const v of ['identical', 'cosmetic', 'both_fail'] as const) assert.ok(!FINDINGS.has(v));
});

test('a component both sides always refuse is not graded, and one compiled in any mode is', () => {
	assert.ok(!is_graded(['both_fail', 'both_fail']));
	assert.ok(!is_graded([]));
	assert.ok(is_graded(['identical', 'identical', 'both_fail', 'both_fail']));
	for (const f of FINDINGS) assert.ok(is_graded(['both_fail', f]));
});

test('warnings compare as a multiset, and only when both compiled', () => {
	assert.ok(!warnings_differ(ok('a', null, ['w1@3', 'w2@3']), ok('a', null, ['w2@3', 'w1@3'])));
	assert.ok(warnings_differ(ok('a', null, ['w1@3']), ok('a', null, ['w1@4'])));
	assert.ok(warnings_differ(ok('a', null, ['w1@3']), ok('a', null, [])));
	assert.ok(!warnings_differ(fail('x'), ok('a', null, ['w'])));
});
