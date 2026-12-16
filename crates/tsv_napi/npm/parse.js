/**
 * `@fuzdev/tsv/parse` - the parse family over the native addon: `parse_<lang>` (the
 * span-only AST as objects, `{locations: true}` adding `loc`) and the `locations.js`
 * reconstruction helpers. The same entry, and the same names, as `@fuzdev/tsv-wasm/parse`, less
 * the WASM lifecycle that entry re-exports from its root (`init`, `init_sync`, `reinstantiate`),
 * which a native addon has no use for.
 *
 * `parse_<lang>` takes the tape route: the addon's raw `parse_tape_<lang>` lays the wire down
 * as words, written into one buffer the JS engine owns and this entry reuses
 * (`tape_buffer.js`), and `tape_engine.js` decodes it with the
 * generated decoder (`tape_decode.js`) into the tree `JSON.parse` would make of the wire (with
 * acorn's `RegExp` / `bigint` for a regex or BigInt literal's `value`) - so
 * this entry's static graph holds the decoder, and the root (`index.js`) does not.
 *
 * The addon comes from `addon.js`, the module the root imports too, so it loads once.
 */

import { from_addon } from './addon.js';
import { create_parse_api } from './api_parse.js';
import { reuse_tape_buffer } from './tape_buffer.js';
import { create_tape_parse } from './tape_engine.js';

export const { parse_svelte, parse_typescript, parse_css } = create_parse_api({
	parse: create_tape_parse(reuse_tape_buffer(from_addon('parse_tape_<lang>')))
});

// The reconstruction helpers - pure JS over the span-only wire, no addon - staged
// beside this file from `crates/tsv_wasm/npm/`, the wasm packages' copy verbatim.
export * from './locations.js';
