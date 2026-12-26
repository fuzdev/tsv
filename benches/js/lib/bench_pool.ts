/**
 * A timed row's passes pooled into one published statistic — the step between the
 * passes' raw sweeps (`RowResult.timings_ns`) and the `BenchmarkStats` a report
 * carries. Shared by every orchestrator that times rows in processes of their own
 * (`bench.ts`, `bench_compile.ts`), so one row means one statistic whichever run
 * timed it; the rules it applies are `bench_plan.ts`'s.
 *
 * @module
 */

import { BenchmarkStats } from '@fuzdev/fuz_util/benchmark_stats.ts';
import {
	stats_confidence_interval_from_summary,
	stats_min_max,
	stats_outliers_mad
} from '@fuzdev/fuz_util/stats.ts';
import { type PassSummary, type PassTimings, sample_sd, t_critical_95 } from './bench_plan.ts';

/**
 * One pass's sweeps with the outlier cleaner run over that pass alone — the
 * library's own cleaner (`BenchmarkStats` runs the same one over the same valid
 * timings), so a pass is cleaned as `BenchmarkStats` cleans a run in one process. Why per
 * pass: `lib/bench_plan.ts` `summarize_passes`.
 */
export function clean_pass(timings_ns: number[]): PassTimings & { outliers_ns: number[] } {
	const { cleaned, outliers } = stats_outliers_mad(timings_ns.filter((t) => isFinite(t) && t > 0));
	return { timings_ns, cleaned_ns: cleaned, outliers_ns: outliers };
}

/**
 * A row's published statistics, from its passes (`summarize_passes`): the library's
 * statistic families, each over the set it means across processes.
 *
 * - the MEAN is the passes' cleaned means weighted equally, and `ops_per_second` its
 *   inverse;
 * - the dispersion (`std_dev_ns`, `cv`) and `min_ns` are over every pass's cleaned
 *   sweeps, around that mean — so a level shift between passes is IN the cv rather
 *   than trimmed out of it;
 * - the upper tail (`p50`–`p99`, `max_ns`) is over every raw sweep, as the library
 *   takes it for one process;
 * - the confidence interval is the PASS-level one (`pass_mean_sd_ns` over the pass
 *   count, Student's t at that count's few degrees of freedom): the variation between
 *   processes is what the mean's error is made of, and sweeps inside one process are
 *   not independent draws of it. Within-pass for a one-pass run, which has nothing
 *   else.
 *
 * Built on the library's own `BenchmarkStats` over the raw sweeps, with the fields
 * that differ across processes replaced, so every consumer reads the type it expects.
 */
export function pooled_stats(summary: PassSummary, outliers_ns: number[]): BenchmarkStats {
	const stats = new BenchmarkStats(summary.timings_ns);
	if (summary.pass_mean_ns.length === 1) return stats;
	const { mean_ns, cleaned_ns } = summary;
	const n = cleaned_ns.length;
	const std_dev_ns = sample_sd(cleaned_ns, mean_ns);
	return Object.assign(stats, {
		mean_ns,
		ops_per_second: 1e9 / mean_ns,
		std_dev_ns,
		cv: std_dev_ns / mean_ns,
		// not `Math.min(...)`: a pooled sample of fast sweeps passes the engines' argument limits
		min_ns: stats_min_max(cleaned_ns).min,
		confidence_interval_ns: stats_confidence_interval_from_summary(
			mean_ns,
			summary.pass_mean_sd_ns!,
			summary.pass_mean_ns.length,
			{ critical: t_critical_95(summary.pass_mean_ns.length - 1) }
		),
		sample_size: n,
		outliers_ns,
		outlier_ratio: outliers_ns.length / (n + outliers_ns.length)
	});
}
