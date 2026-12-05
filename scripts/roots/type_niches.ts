/**
 * `type-niches`'s root (`scripts/type_niches.ts`). Its reach: the checkout read-only, its
 * `target/` for the build directories, and `cargo` with cargo's variables (`CARGO_PASS_ENV`)
 * plus `TYPE_NICHES_CARGO_ENV`.
 *
 * @module
 */

import { set_exit_code } from '@fuzdev/gro/exit.ts';
import { spawn } from '@fuzdev/gro/spawn.ts';

import { CARGO_PASS_ENV } from '../cargo_env.ts';
import { run_type_niches, TYPE_NICHES_CARGO_ENV } from '../type_niches.ts';
import { open_checkout, open_target } from './checkout.ts';

const checkout = await open_checkout();
set_exit_code(
	await run_type_niches({
		checkout: checkout.readonly(),
		target: await open_target(checkout),
		cargo: spawn.program('cargo', { pass_env: CARGO_PASS_ENV, env: TYPE_NICHES_CARGO_ENV })
	})
);
