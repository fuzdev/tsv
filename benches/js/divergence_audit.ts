/**
 * Divergence Detection Audit Script
 *
 * Runs every detection pattern against each divergence documented in the
 * `conformance_prettier*.md` family and reports:
 * 1. Which documented divergences a pattern actually DETECTS on the fixture's committed
 *    prettier forms (coverage is computed, and partial by design; exit 1 on a genuine
 *    detection gap)
 * 2. Separately, the patterns' `fixtures[]` listing drift (bookkeeping)
 *
 * Usage:
 *   npm run divergence:audit
 *   npm run divergence:audit -- --json
 *
 * The library half: `run_divergence_audit` reads through the deps its root
 * (`roots/divergence_audit.ts`) binds, read-only handles on `tests/fixtures` and `docs/`.
 */

import { args_parse, argv_parse } from '@fuzdev/fuz_util/args.ts';
import * as s from '@fuzdev/fuz_schema/schema.ts';
import { meta } from '@fuzdev/fuz_schema/meta.ts';

import {
	type AuditReportDeps,
	format_audit_report,
	generate_audit_report
} from './lib/divergence/validation.ts';

const AuditArgs = s.strip_object({
	json: s.with_default(s.boolean, false),
	help: meta(s.with_default(s.boolean, false), { aliases: ['h'] })
});

function print_usage(): void {
	console.log(`
Usage: npm run divergence:audit -- [options]

Options:
  --json    Output results as JSON
  --help    Show this help message

Examples:
  npm run divergence:audit             # Human-readable report
  npm run divergence:audit -- --json   # Machine-readable JSON
`);
}

/**
 * Runs the audit over `argv` (the arguments after the script).
 * @returns the exit code: 1 on an argument error, a broken listing, or a detection gap
 * (a human-readable report only), else 0
 */
export async function run_divergence_audit(
	deps: AuditReportDeps,
	argv: ReadonlyArray<string>
): Promise<number> {
	const parsed = args_parse(argv_parse([...argv]), AuditArgs);
	if (!parsed.ok) {
		console.error(parsed.issues.map(s.format_issue).join('\n'));
		print_usage();
		return 1;
	}
	const args = parsed.value;

	if (args.help) {
		print_usage();
		return 0;
	}

	const report = await generate_audit_report(deps);

	if (args.json) {
		console.log(JSON.stringify(report, null, 2));
	} else {
		console.log(format_audit_report(report));
		console.log('');

		// A broken listing is a hard error — it points at nothing on disk. (The
		// gate for it is `fixture_coverage_test`, in `test:node`; reported
		// here too since this audit is where a listing is read.)
		if (report.missing_pattern_fixtures.length > 0) {
			const count = report.missing_pattern_fixtures.reduce((n, m) => n + m.fixtures.length, 0);
			console.log(`\x1b[31mFAIL: ${count} pattern fixture listing(s) point at no directory\x1b[0m`);
			return 1;
		}

		// Exit non-zero on genuine detection gaps only. Coverage is partial by
		// design (docs/divergence_detector.md §Traceability), so this is a WARN
		// that reports work, not a broken invariant — but it now names fixtures
		// no detector can see, rather than fixtures nobody wrote down.
		if (report.stats.total_undetected > 0 || report.stats.total_partial > 0) {
			console.log(
				`\x1b[33mWARN: ${report.stats.total_undetected} documented divergences are detected ` +
					`by no pattern; ${report.stats.total_partial} more leave hunks unexplained\x1b[0m`
			);
			if (report.stats.total_unlisted_but_explained > 0) {
				console.log(
					`      (${report.stats.total_unlisted_but_explained} more are fully explained but ` +
						`unlisted in fixtures[] — bookkeeping, not a gap)`
				);
			}
			return 1;
		}
		console.log('\x1b[32mPASS: every gradeable documented divergence is fully explained\x1b[0m');
	}
	return 0;
}
