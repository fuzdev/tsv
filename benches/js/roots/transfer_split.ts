/**
 * `transfer:split:run`'s root (`benches/js/transfer_split.ts`). Its reach: the corpus, read by
 * the library; the profile-guided N-API addon the bench loads; and the harness's `node_modules`,
 * for yuku and oxc-parser.
 *
 * It runs from the checkout's root, where the corpus paths resolve (`exit_unless_checkout_cwd`).
 *
 * @module
 */

import { set_exit_code } from '@fuzdev/gro/exit.ts';

import { exit_unless_checkout_cwd, open_checkout } from '../../../scripts/roots/checkout.ts';
import { run_transfer_split } from '../transfer_split.ts';

const checkout = await open_checkout();
exit_unless_checkout_cwd(checkout);
const gc = (globalThis as { gc?: () => void }).gc;
set_exit_code(await run_transfer_split({ ...(gc ? { gc } : {}) }));
