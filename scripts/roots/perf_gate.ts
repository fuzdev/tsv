/**
 * `perf:gate`'s root (`scripts/perf_gate.ts`). Its reach is `branch:report`'s, narrowed to what
 * the gate runs (`scripts/roots/branch_report.ts` lists it): the checkout read-only, the
 * corpus by its path, the shared build cache `$HOME/.cache/tsv/branch_report` read and written
 * beneath its handle, `nice` with the build environment, `git`, `tar`, the side's toolchain
 * probes, and each side's built `tsv_debug`, run beneath the cache's handle with gro's base
 * environment alone.
 *
 * The load average comes from `node:os`, as `branch:report`'s does: no host module reports it.
 *
 * @module
 */

import { loadavg } from 'node:os';

import { fs, type FsDir } from '@fuzdev/gro/fs.ts';
import { create_fs_paths, type FsPaths } from '@fuzdev/gro/fs_paths.ts';
import { cwd } from '@fuzdev/gro/cwd.ts';
import { env } from '@fuzdev/gro/env.ts';
import { pid } from '@fuzdev/gro/pid.ts';
import { args } from '@fuzdev/gro/args.ts';
import { set_exit_code } from '@fuzdev/gro/exit.ts';
import { spawn } from '@fuzdev/gro/spawn.ts';

import { CORPORA_COLLECTIONS } from '../../benches/js/lib/corpora.ts';
import { create_report_cache, create_report_programs } from '../branch_report/programs.ts';
import { HarnessError } from '../git_snapshot.ts';
import { parse_perf_gate_args, run_perf_gate } from '../perf_gate.ts';
import { open_checkout } from './checkout.ts';

/** The directory at `path`, absolute, made when missing, opened through the boundary that
 * follows a path's symlinks. */
const open_made_dir = async (fs_paths: FsPaths, path: string): Promise<FsDir> => {
	const opened = await fs_paths.open_path(path);
	if (opened.path === '') return opened.dir;
	await opened.dir.mkdir(opened.path, { recursive: true });
	return opened.dir.dir(opened.path);
};

// a run that can't start is a harness error, exit 2, as every failure but a regression
let code = 2;
try {
	const options = parse_perf_gate_args(args, CORPORA_COLLECTIONS);
	const home = env.narrow(['HOME']).get('HOME');
	if (home === undefined) throw new HarnessError('HOME is unset, so the build cache has no home');
	const fs_paths = create_fs_paths(fs, { cwd: cwd(), home });
	const cache = create_report_cache(
		spawn,
		await open_made_dir(fs_paths, `${home}/.cache/tsv/branch_report`)
	);
	code = await run_perf_gate(
		{
			host: {
				checkout: (await open_checkout()).readonly(),
				fs_paths,
				cache,
				...create_report_programs({ spawn, usr_bin: null }),
				pid
			},
			load_1m: () => loadavg()[0]!,
			print: (line) => console.log(line),
			print_error: (line) => console.error(line)
		},
		options
	);
} catch (err) {
	console.error(`perf:gate: error: ${err instanceof Error ? err.message : String(err)}`);
}
set_exit_code(code);
