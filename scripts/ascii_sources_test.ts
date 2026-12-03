/**
 * The ASCII rule (`scripts/ascii_sources.ts`) over the checkout's own sources, with no build:
 * every script beneath `crates/tsv_wasm/npm/` and `crates/tsv_napi/npm/` (the hand-written facade,
 * entries, CLI and loader, and the generated tape decoder), and the `///` doc comments of
 * `crates/tsv_wasm/src/lib.rs`, which wasm-bindgen copies into the glue as JSDoc. The patcher's
 * generated entries are held by `scripts/patch_npm_package_test.ts`, the staged packages by
 * `scripts/validate_artifacts.ts`.
 */

import { deepStrictEqual, ok } from 'node:assert';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { fs } from '@fuzdev/gro/fs.ts';
import { test } from 'vitest';

import { format_non_ascii_site, is_shipped_script, non_ascii_sites } from './ascii_sources.ts';

const CHECKOUT = join(dirname(fileURLToPath(import.meta.url)), '..');

/** The directories whose every script ships in an npm package. */
const NPM_SOURCE_DIRS = ['crates/tsv_wasm/npm', 'crates/tsv_napi/npm'];

/** The source whose `///` doc comments reach the wasm-bindgen glue. */
const GLUE_DOC_SOURCE = 'crates/tsv_wasm/src/lib.rs';

test('non_ascii_sites names each character outside ASCII by line and code-point column', () => {
	deepStrictEqual(non_ascii_sites('plain\n// ok\n'), []);
	deepStrictEqual(non_ascii_sites('a\n x — y \u{1F600}z\né'), [
		{ line: 2, column: 4, code_point: 0x2014 },
		{ line: 2, column: 8, code_point: 0x1f600 },
		{ line: 3, column: 1, code_point: 0xe9 }
	]);
	deepStrictEqual(
		format_non_ascii_site('a.js', { line: 2, column: 4, code_point: 0x2014 }),
		"a.js:2:4: U+2014 '—' is not ASCII (respell a comment in ASCII; in a literal, escape it: \\u2014)"
	);
	deepStrictEqual(
		format_non_ascii_site('a.js', { line: 1, column: 1, code_point: 0x1f600 }),
		"a.js:1:1: U+1F600 '\u{1F600}' is not ASCII (respell a comment in ASCII; in a literal, escape it: \\u{1F600})"
	);
	ok(is_shipped_script('cli.js') && is_shipped_script('bin.cjs') && is_shipped_script('x.mjs'));
	ok(!is_shipped_script('index.d.ts') && !is_shipped_script('README.md'));
});

test('every npm source script is ASCII', async () => {
	const checkout = (await fs.open_dir(CHECKOUT)).readonly();
	const failures: Array<string> = [];
	let scripts = 0;
	for (const dir of NPM_SOURCE_DIRS) {
		for await (const entry of checkout.list(dir)) {
			if (entry.kind !== 'file' || !is_shipped_script(entry.name)) continue;
			scripts++;
			const path = `${dir}/${entry.name}`;
			for (const site of non_ascii_sites(await checkout.read_text(path))) {
				failures.push(format_non_ascii_site(path, site));
			}
		}
	}
	ok(scripts > 0, 'no npm source script found');
	deepStrictEqual(failures, []);
});

test('every `///` doc comment wasm-bindgen copies into the glue is ASCII', async () => {
	const checkout = (await fs.open_dir(CHECKOUT)).readonly();
	const failures: Array<string> = [];
	const lines = (await checkout.read_text(GLUE_DOC_SOURCE)).split('\n');
	for (const [index, line] of lines.entries()) {
		if (!/^\s*\/\/\/(?!\/)/.test(line)) continue;
		for (const site of non_ascii_sites(line)) {
			failures.push(format_non_ascii_site(GLUE_DOC_SOURCE, { ...site, line: index + 1 }));
		}
	}
	deepStrictEqual(failures, []);
});
