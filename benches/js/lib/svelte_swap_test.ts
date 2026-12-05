/**
 * Tests for the Svelte parse swap's pure half (`svelte_swap.ts`): where its resolve hook sends a
 * specifier, and the adapter's version guard. Installing the hooks is the check's and the
 * bench's to exercise. Dependency-free, so it gates in `npm run test:node`.
 */

import assert from 'node:assert';
import { test } from 'vitest';

import {
	ADAPTER_SVELTE_VERSION,
	check_adapter_version,
	resolve_swap_url,
	SWAP_STATE_SPECIFIER,
	svelte_swap_urls
} from './svelte_swap.ts';

const urls = svelte_swap_urls('/x/node_modules/svelte');
const STATE = 'file:///tsv/benches/js/lib/svelte_swap.ts';
const COMPILER = 'file:///x/node_modules/svelte/src/compiler/index.js';
const PARSE_DIR = 'file:///x/node_modules/svelte/src/compiler/phases/1-parse';

test('the served modules sit inside the patched Svelte', () => {
	assert.strictEqual(urls.parse_index, `${PARSE_DIR}/index.js`);
	assert.strictEqual(urls.override, `${PARSE_DIR}/__tsv_parse.js`);
	assert.strictEqual(urls.adapter, `${PARSE_DIR}/__tsv_adapter.js`);
});

test("the compiler's import of the parse phase lands on the override", () => {
	assert.strictEqual(
		resolve_swap_url('./phases/1-parse/index.js', COMPILER, urls, STATE),
		urls.override
	);
	// the migrator's import, from another directory, too
	assert.strictEqual(
		resolve_swap_url(
			'../phases/1-parse/index.js',
			'file:///x/node_modules/svelte/src/compiler/migrate/index.js',
			urls,
			STATE
		),
		urls.override
	);
});

test('a file URL import of the parse phase lands on the override too', () => {
	assert.strictEqual(resolve_swap_url(urls.parse_index, undefined, urls, STATE), urls.override);
	assert.strictEqual(
		resolve_swap_url(`${urls.parse_index}?tsv-stock`, undefined, urls, STATE),
		null
	);
});

test("the override's way back to stock passes through", () => {
	assert.strictEqual(resolve_swap_url('./index.js?tsv-stock', urls.override, urls, STATE), null);
});

test('the served modules resolve to themselves, since no file backs them', () => {
	assert.strictEqual(
		resolve_swap_url('./__tsv_adapter.js', urls.override, urls, STATE),
		urls.adapter
	);
	assert.strictEqual(
		resolve_swap_url('./__tsv_parse.js', urls.adapter, urls, STATE),
		urls.override
	);
});

test('the state specifier is the swap module itself', () => {
	assert.strictEqual(resolve_swap_url(SWAP_STATE_SPECIFIER, urls.override, urls, STATE), STATE);
});

test('everything else is left to Node', () => {
	assert.strictEqual(resolve_swap_url('acorn', urls.override, urls, STATE), null);
	assert.strictEqual(resolve_swap_url('../../errors.js', urls.adapter, urls, STATE), null);
	assert.strictEqual(resolve_swap_url('./phases/1-parse/index.js', undefined, urls, STATE), null);
	// another Svelte's parse phase is not this swap's
	assert.strictEqual(
		resolve_swap_url(
			'./phases/1-parse/index.js',
			'file:///y/node_modules/svelte/src/compiler/index.js',
			urls,
			STATE
		),
		null
	);
});

test('the version guard takes only the release the adapter was read against', () => {
	assert.strictEqual(check_adapter_version(ADAPTER_SVELTE_VERSION), null);
	assert.match(check_adapter_version('5.99.0') ?? '', /re-read the copied checks/);
	assert.match(check_adapter_version('') ?? '', /\(no version\)/);
});
