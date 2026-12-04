/**
 * Tests for the compare-time dialect normalizer (`normalize_oracle_dialect`) — the rule list
 * its Rust twin (`tsv_debug`'s `oracle_dialect`) tests too.
 */

import { deepStrictEqual, strictEqual } from 'node:assert';
import { test } from 'vitest';

import { normalize_oracle_dialect } from './oracle_dialect.ts';

test("acorn-typescript's `arguments` becomes `options` in its place", () => {
	const node = normalize_oracle_dialect({
		type: 'ImportExpression',
		start: 0,
		end: 9,
		source: { type: 'Literal' },
		arguments: [{ type: 'ObjectExpression' }],
		leadingComments: []
	});
	deepStrictEqual(Object.keys(node), [
		'type',
		'start',
		'end',
		'source',
		'options',
		'phase',
		'leadingComments'
	]);
	deepStrictEqual((node as Record<string, unknown>).options, { type: 'ObjectExpression' });
	strictEqual((node as Record<string, unknown>).phase, null);
});

test('an import expression with no second argument reads `options: null`', () => {
	for (const oracle of [
		{ type: 'ImportExpression', source: {} },
		{ type: 'ImportExpression', source: {}, options: null },
		{ type: 'ImportExpression', source: {}, arguments: [] }
	]) {
		const node = normalize_oracle_dialect(oracle) as Record<string, unknown>;
		strictEqual(node.options, null);
		strictEqual('arguments' in node, false);
	}
});

test('module declarations gain the full shape and keep what they have', () => {
	const program = normalize_oracle_dialect({
		type: 'Program',
		body: [
			{ type: 'ImportDeclaration', specifiers: [{ type: 'ImportSpecifier' }] },
			{
				type: 'ExportNamedDeclaration',
				exportKind: 'type',
				attributes: [{ type: 'ImportAttribute' }],
				specifiers: [{ type: 'ExportSpecifier' }]
			},
			{ type: 'ExportAllDeclaration' },
			{ type: 'ExportDefaultDeclaration' },
			{ type: 'ImportDeclaration', phase: 'defer', importKind: 'value', attributes: [] }
		]
	});
	const body = program.body as Array<Record<string, any>>;
	strictEqual(body[0]!.importKind, 'value');
	strictEqual(body[0]!.phase, null);
	deepStrictEqual(body[0]!.attributes, []);
	strictEqual(body[0]!.specifiers[0].importKind, 'value');
	strictEqual(body[1]!.exportKind, 'type');
	deepStrictEqual(body[1]!.attributes, [{ type: 'ImportAttribute' }]);
	strictEqual(body[1]!.specifiers[0].exportKind, 'value');
	strictEqual(body[2]!.exportKind, 'value');
	deepStrictEqual(body[2]!.attributes, []);
	strictEqual(body[3]!.exportKind, 'value');
	strictEqual('attributes' in body[3]!, false);
	strictEqual(body[4]!.phase, 'defer');
});

test('other nodes are untouched, and normalizing is idempotent', () => {
	const call = { type: 'CallExpression', arguments: [], callee: { type: 'Import' } };
	deepStrictEqual(normalize_oracle_dialect(structuredClone(call)), call);
	const once = normalize_oracle_dialect({ type: 'ImportExpression', arguments: [{ type: 'X' }] });
	deepStrictEqual(normalize_oracle_dialect(structuredClone(once)), once);
});
