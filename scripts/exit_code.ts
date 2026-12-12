/**
 * The exit code for a child a signal ended, as a shell reports it: `128 + N` for signal `N`,
 * for the Node-native closures that know a signal only by name (`build:stamped`'s
 * `scripts/roots/cargo_build.ts` and the release's `scripts/release/node_host.ts`). A gro-hosted
 * script reads the number from its `SpawnResult`'s `signal_number` instead. `node:os` only, so
 * `build:stamped`'s closure can import it.
 *
 * @module
 */

import { constants } from 'node:os';

/** `128 +` the number of the signal named `signal`, `1` for a name this platform doesn't number. */
export function signal_exit_code(signal: string): number {
	const number = (constants.signals as Record<string, number | undefined>)[signal];
	return number === undefined ? 1 : 128 + number;
}
