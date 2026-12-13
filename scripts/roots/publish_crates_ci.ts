/**
 * `publish:crates:ci`'s entry: the crates not yet live at the workspace version published from
 * the release workflow, by crates.io trusted publishing (`scripts/publish_crates_ci.ts`).
 *
 * A named exception to the host-module rule: this entry and everything it imports use Node's
 * own `node:*` modules and no package, because the release workflow's `publish_crates` job runs
 * it holding a crates.io token, and so installs nothing (docs/tasks.md §`publish:crates:ci`).
 * `scripts/no_package_closure_test.ts` (in `test:node`) holds this module and everything beneath
 * it to no package import.
 *
 * The checkout is this module's own location, never the working directory. It reads the
 * workspace manifests there, runs `git` and `cargo` by name through `PATH` with no shell, in the
 * checkout, with the whole environment (cargo reads `CARGO_REGISTRY_TOKEN`), and reads the
 * crates.io API with Node's `fetch`. Its deps are `create_publish_crates_ci_deps`'
 * (`scripts/release/node_host.ts`).
 *
 * @module
 */

import process from 'node:process';

import { run_publish_crates_ci } from '../publish_crates_ci.ts';
import { create_publish_crates_ci_deps, entry_checkout } from '../release/node_host.ts';

process.exitCode = await run_publish_crates_ci(
	create_publish_crates_ci_deps(entry_checkout(import.meta.url)),
	process.argv.slice(2)
);
