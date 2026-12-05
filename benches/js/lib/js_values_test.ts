/**
 * Tests for the one exception the decoded-tree comparisons make (`js_values.ts`) and its three
 * readers: the parse diff (`diff_asts` under `ours_form: 'npm'`), the `loc` cross-grade
 * (`tree_wire_difference`, `loc_definition_violation`'s `'npm'` form), each graded both ways —
 * acorn's value passes, the JSON wire's spelling or a wrong value fails, and the exception
 * reaches no other value.
 */

import { strictEqual, ok, match } from 'node:assert';
import { test } from 'vitest';

import {
	acorn_bigint_value,
	acorn_literal_value,
	acorn_regexp_value,
	js_value_difference,
	json_wire_replacer,
	literal_values_replacer
} from './js_values.ts';
import {
	first_difference,
	loc_definition_violation,
	tree_wire_difference
} from './loc_cross_grade.ts';
import { diff_asts } from './parse_diff.ts';

const regex_literal = (pattern: string, flags: string, value: unknown = {}) => ({
	type: 'Literal',
	start: 0,
	end: pattern.length + flags.length + 2,
	value,
	raw: `/${pattern}/${flags}`,
	regex: { pattern, flags }
});

const bigint_literal = (raw: string, digits: string, value: unknown = digits) => ({
	type: 'Literal',
	start: 0,
	end: raw.length,
	value,
	raw,
	bigint: digits
});

test("acorn's rules: a RegExp or null, a BigInt from the raw text less its separators", () => {
	const r = acorn_regexp_value('a(b)', 'gu')!;
	strictEqual(r.source, 'a(b)');
	strictEqual(r.flags, 'gu');
	strictEqual(acorn_regexp_value('(', ''), null);
	strictEqual(acorn_regexp_value('a', 'zz'), null);
	strictEqual(acorn_bigint_value('0x1_0n'), 16n);
	strictEqual(acorn_bigint_value('1_000n'), 1000n);
	strictEqual(acorn_bigint_value('0b11n'), 3n);
});

test('only a Literal carrying regex or bigint takes the exception', () => {
	ok(acorn_literal_value(regex_literal('a', '')) !== undefined);
	ok(acorn_literal_value(bigint_literal('1n', '1')) !== undefined);
	strictEqual(acorn_literal_value({ type: 'Literal', value: 'a', raw: "'a'" }), undefined);
	strictEqual(acorn_literal_value({ type: 'Identifier', bigint: '1', raw: '1n' }), undefined);
});

test("js_value_difference passes acorn's value and nothing else", () => {
	strictEqual(js_value_difference(/a/g, regex_literal('a', 'g')), null);
	strictEqual(js_value_difference(null, regex_literal('(', '')), null);
	strictEqual(js_value_difference(16n, bigint_literal('0x1_0n', '16')), null);
	match(js_value_difference({}, regex_literal('a', 'g'))!, /object vs acorn's RegExp/);
	match(js_value_difference(/a/, regex_literal('a', 'g'))!, /vs acorn's RegExp \/a\/g/);
	match(js_value_difference(/(?:)/, regex_literal('(', ''))!, /vs acorn's null/);
	match(js_value_difference('16', bigint_literal('0x1_0n', '16'))!, /"16" vs acorn's 16n/);
	// the BigInt is re-derived from `raw`, so a wire whose digits disagree with its raw text is
	// caught whichever field the tree was built from
	match(js_value_difference(17n, bigint_literal('0x1_0n', '17'))!, /17n vs acorn's 16n/);
});

test("diff_asts grades the two values against acorn's under ours_form 'npm', and only there", () => {
	const canonical = () => ({
		type: 'Program',
		body: [regex_literal('a', 'g'), bigint_literal('1_0n', '10')]
	});
	const ours = (regex: unknown, big: unknown) => ({
		type: 'Program',
		body: [regex_literal('a', 'g', regex), bigint_literal('1_0n', '10', big)]
	});
	const run = (o: unknown, form?: 'json' | 'npm') => {
		const c = canonical();
		return diff_asts(o, c, {
			source: '',
			canonical_root: c,
			language: 'typescript',
			...(form === undefined ? {} : { ours_form: form })
		}).diffs.map((d) => `${d.kind} ${d.path}`);
	};
	strictEqual(run(ours(/a/g, 10n), 'npm').length, 0);
	strictEqual(run(ours({}, '10')).length, 0);
	// the JSON spellings, wrong values, or a json-form run handed acorn's values
	match(run(ours({}, '10'), 'npm').join(), /value_mismatch body\[0\]\.value.*body\[1\]\.value/);
	match(run(ours(/b/g, 11n), 'npm').join(), /body\[0\]\.value.*body\[1\]\.value/);
	match(run(ours(/a/g, 10n)).join(), /body\[1\]\.value/);
});

test("tree_wire_difference and the loc cross-grade's npm form hold the tree to acorn's values", () => {
	const wire = { type: 'Program', body: [bigint_literal('10n', '10')] };
	const tree = { type: 'Program', body: [bigint_literal('10n', '10', 10n)] };
	strictEqual(tree_wire_difference(tree, wire), null);
	match(
		tree_wire_difference(structuredClone(wire), wire)!,
		/\$\.body\[0\]\.value: "10" vs acorn's 10n/
	);
	match(first_difference(tree, wire)!, /10n vs "10"/);
	const source = '10n';
	const span = {
		type: 'Program',
		start: 0,
		end: 3,
		body: [bigint_literal('10n', '10', 10n)],
		sourceType: 'module'
	};
	const loc_wire = {
		type: 'Program',
		start: 0,
		end: 3,
		loc: { start: { line: 1, column: 0 }, end: { line: 1, column: 3 } },
		body: [
			{
				...bigint_literal('10n', '10'),
				loc: { start: { line: 1, column: 0 }, end: { line: 1, column: 3 } }
			}
		],
		sourceType: 'module'
	};
	strictEqual(loc_definition_violation(loc_wire, span, source, 'typescript', 'npm'), null);
	ok(loc_definition_violation(loc_wire, span, source, 'typescript') !== null);
});

test('the replacers: the JSON wire spelling, and the literal spelling that keeps values apart', () => {
	const tree = {
		type: 'Program',
		body: [
			regex_literal('a', 'g', /a/g),
			regex_literal('(', '', null),
			bigint_literal('1_0n', '10', 10n),
			{ type: 'Literal', value: 'x', raw: "'x'" }
		]
	};
	strictEqual(
		JSON.stringify(tree, json_wire_replacer),
		JSON.stringify({
			type: 'Program',
			body: [
				regex_literal('a', 'g'),
				regex_literal('(', ''),
				bigint_literal('1_0n', '10'),
				{ type: 'Literal', value: 'x', raw: "'x'" }
			]
		})
	);
	const literal = JSON.stringify(tree, literal_values_replacer);
	match(literal, /"value":"\/a\/g"/);
	match(literal, /"value":null/);
	match(literal, /"value":"10n"/);
	// a different regex or BigInt spells differently, where the wire's `{}` / digits could not
	ok(
		JSON.stringify({ v: /a/g }, literal_values_replacer) !==
			JSON.stringify({ v: /a/ }, literal_values_replacer)
	);
});
