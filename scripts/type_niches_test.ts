/**
 * `type_niches`: the `-Zprint-type-sizes` reader and the niche-tag test over it.
 */

import { deepStrictEqual, strictEqual } from 'node:assert';
import { test } from 'vitest';

import { is_niche_tagged, niche_rows, parse_type_sizes } from './type_niches.ts';

const PRINTOUT = [
	'print-type-size type: `ast::color::Color`: 52 bytes, alignment: 4 bytes',
	'print-type-size     variant `Rgb`: 52 bytes',
	'print-type-size         field `.0`: 52 bytes',
	'print-type-size     variant `Hsl`: 40 bytes',
	'print-type-size     variant `Named`: 0 bytes',
	'print-type-size type: `tsv_css::ast::Color`: 52 bytes, alignment: 4 bytes',
	'print-type-size     variant `Rgb`: 52 bytes',
	'print-type-size     variant `Hsl`: 40 bytes',
	'print-type-size     variant `Named`: 0 bytes',
	'print-type-size type: `tsv_ts::ast::TSType`: 24 bytes, alignment: 4 bytes',
	'print-type-size     discriminant: 4 bytes',
	'print-type-size     variant `A`: 20 bytes',
	'print-type-size     variant `B`: 20 bytes',
	'print-type-size     variant `C`: 4 bytes',
	'print-type-size type: `ast::Fragment`: 12 bytes, alignment: 4 bytes',
	'print-type-size     variant `A`: 12 bytes',
	'print-type-size     variant `B`: 8 bytes',
	'print-type-size     variant `C`: 0 bytes',
	'print-type-size type: `std::option::Option<u32>`: 8 bytes, alignment: 4 bytes',
	''
].join('\n');

test('reads each type, its discriminant and variants', () => {
	const types = parse_type_sizes(PRINTOUT);
	const ts_type = types.get('tsv_ts::ast::TSType')!;
	strictEqual(ts_type.size, 24);
	strictEqual(ts_type.discriminant, 4);
	deepStrictEqual(
		ts_type.variants.map((v) => v.name),
		['A', 'B', 'C']
	);
	strictEqual(types.get('tsv_css::ast::Color')!.discriminant, null);
});

test('a niche needs three variants, two with a payload, and no discriminant', () => {
	const types = parse_type_sizes(PRINTOUT);
	strictEqual(is_niche_tagged(types.get('tsv_css::ast::Color')!), true);
	strictEqual(is_niche_tagged(types.get('tsv_ts::ast::TSType')!), false);
	strictEqual(
		is_niche_tagged({
			name: 'two',
			size: 8,
			discriminant: null,
			variants: [
				{ name: 'A', size: 8 },
				{ name: 'B', size: 4 }
			]
		}),
		false
	);
});

test('a crate-relative row with a full-path twin is dropped; one without is kept', () => {
	const types = parse_type_sizes(PRINTOUT);
	const rows = niche_rows(types, new Map());
	deepStrictEqual(
		rows.map((r) => r.name),
		['ast::Fragment', 'tsv_css::ast::Color']
	);
	strictEqual(rows[1]!.wasm32, null);
});
