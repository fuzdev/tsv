/**
 * Size-bundle entry: the JS of rsvelte's N-API package, the loader the `rsvelte-parse` rows require.
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * external) and adds the result to its row as `js_bytes`.
 */

export * as rsvelte from '@rsvelte/vite-plugin-svelte-native';
