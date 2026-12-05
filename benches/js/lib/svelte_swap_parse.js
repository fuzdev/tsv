/**
 * The Svelte parse swap's override of `phases/1-parse/index.js`: everything stock exports,
 * with `parse` dispatching on the swap's state — stock Svelte's own `parse` while no tsv parse
 * is set, the adapter over tsv's `parse_svelte` while one is.
 *
 * ⚠️ Never imported by path: `svelte_swap.ts` serves it in place of the module it overrides,
 * at `<svelte>/src/compiler/phases/1-parse/__tsv_parse.js`, so its relative imports are
 * Svelte's own modules. Stock is reached at `./index.js?tsv-stock` — the one URL the hook
 * passes through — and `#tsv-svelte-swap` is the swap's state module, mapped by the hook.
 *
 * One override that dispatches on a flag, rather than a module per side, is what lets both
 * sides run in one process against one Svelte instance (`svelte_swap.ts` §One instance).
 *
 * @module
 */

import * as state from '../../state.js';
import { parse as stock_parse } from './index.js?tsv-stock';
import { parse_tsv } from './__tsv_adapter.js';
// @ts-expect-error mapped by the swap's resolve hook
import { svelte_swap } from '#tsv-svelte-swap';

export * from './index.js?tsv-stock';

/**
 * Svelte's `parse(template, loose)`, swapped while `svelte_swap.parse_svelte` is set.
 * @param {string} template
 * @param {boolean} [loose]
 */
export function parse(template, loose = false) {
	const parse_svelte = svelte_swap.parse_svelte;
	if (parse_svelte === null) return stock_parse(template, loose);
	state.set_source(template);
	if (loose) {
		throw new Error('the tsv parse swap has no loose parse: tsv has no error-tolerant mode');
	}
	return parse_tsv(template, parse_svelte);
}
