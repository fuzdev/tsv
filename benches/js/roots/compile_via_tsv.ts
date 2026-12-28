/**
 * `compile:via-tsv:run`'s root (`benches/js/compile_via_tsv.ts`). Its reach: the corpus and the
 * sidecar's Svelte install, read by the library; the checkout's `corpus`-profile N-API addon,
 * loaded into this process; and the checkout's `target/corpus/tsv_debug`, run in the checkout
 * with gro's base environment and the panic hook's backtrace switches (`TSV_DEBUG_PASS_ENV`); and
 * `git` with git's local environment, for whether the snapshot is as committed and at which tree.
 *
 * It runs from the checkout's root, where the corpus and sidecar paths resolve, and refuses any
 * other working directory first (`exit_unless_checkout_cwd`).
 *
 * @module
 */

import { set_exit_code } from '@fuzdev/gro/exit.ts';
import { argv } from 'node:process';

import { exit_unless_checkout_cwd, open_checkout } from '../../../scripts/roots/checkout.ts';
import { open_checkout_program } from '../../../scripts/roots/checkout_program.ts';
import { parse_compile_via_tsv_args, run_compile_via_tsv } from '../compile_via_tsv.ts';
import { TSV_DEBUG_CORPUS, TSV_DEBUG_PASS_ENV } from '../lib/tsv_debug_server.ts';
import { stamp_git } from './harvest_deps.ts';

const checkout = await open_checkout();
exit_unless_checkout_cwd(checkout);
const checkout_program = await open_checkout_program(checkout);
let args;
try {
	args = parse_compile_via_tsv_args(argv.slice(2));
} catch (e) {
	console.error(e instanceof Error ? e.message : String(e));
	set_exit_code(2);
}
if (args !== undefined) {
	const code = await run_compile_via_tsv(
		{
			open_tsv_debug: () => checkout_program(TSV_DEBUG_CORPUS, { pass_env: TSV_DEBUG_PASS_ENV }),
			git: stamp_git(checkout)
		},
		args
	);
	set_exit_code(code);
}
