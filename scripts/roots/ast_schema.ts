/**
 * `check:ast-schema`' and `ast-schema:update`'s root (`scripts/ast_schema.ts`). Its reach: the
 * checkout's `crates/tsv_wasm/types/`, `crates/tsv_wasm/npm/` and `crates/tsv_lang/src/tape/`,
 * read always and written under `--update`; it runs no program.
 *
 * @module
 */

import { args } from '@fuzdev/gro/args.ts';
import { set_exit_code } from '@fuzdev/gro/exit.ts';
import { fs } from '@fuzdev/gro/fs.ts';

import { run_ast_schema } from '../ast_schema.ts';
import { CHECKOUT_PATH } from './checkout.ts';

const unknown = args.filter((arg) => arg !== '--update');
if (unknown.length > 0) {
	console.error(`unknown argument(s) ${unknown.join(', ')} — the one flag is --update`);
	set_exit_code(2);
} else {
	// each opened by its path, so a write grant on the directory alone reaches it
	const open = (path: string) => fs.open_dir(`${CHECKOUT_PATH}/${path}`);
	set_exit_code(
		await run_ast_schema(
			{
				types: await open('crates/tsv_wasm/types'),
				npm: await open('crates/tsv_wasm/npm'),
				tape: await open('crates/tsv_lang/src/tape')
			},
			args.includes('--update')
		)
	);
}
