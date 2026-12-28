/**
 * The verdicts of `npm run compile:via-tsv` (`compile_via_tsv.ts`): one component compiled by
 * stock Svelte and by the same Svelte with tsv's parse swapped in (`svelte_swap.ts`), the two
 * outcomes graded into one verdict. Pure and node-modules-free, graded by
 * `compile_via_tsv_grade_test.ts`.
 *
 * Both sides run the same analyze, transform and print phases on one Svelte instance, so a
 * byte difference in their output can only come from the AST the parse phase handed on —
 * tsv's, through the adapter, against Svelte's own.
 *
 * @module
 */

/** One side's compile of one component, for one target. */
export type CompileOutcome =
	| {
			ok: true;
			/** The mode it was compiled in, passed or inferred: `true` for runes. */
			runes: boolean;
			js: string;
			/** `null` for a component with no `<style>`. */
			css: string | null;
			/** Each warning as `code@offset` (`code` alone when it has no position), in order. */
			warnings: string[];
	  }
	| {
			ok: false;
			/** The compiler error's `code`, `null` for an error that carries none. */
			code: string | null;
			/** The message's first line. */
			message: string;
			/** A crash of tsv's own (a caught panic) rather than a rejection. */
			crash: boolean;
	  };

/** The first-pass verdict, read off the two outcomes alone. */
export type PairClass =
	/** Both compiled, JS and CSS byte for byte. */
	| 'identical'
	/** Both compiled, the CSS the same and the JS not: `compile_parity` grades it. */
	| 'js_differs'
	/**
	 * Both compiled, in different modes: Svelte's analysis infers another from tsv's AST. Its own
	 * verdict because some components print the same code in either mode.
	 */
	| 'mode_differs'
	/** Both compiled and the CSS differs — no canonicalizer reads CSS, so this is a difference. */
	| 'css_differs'
	/** Stock compiled; the swapped side refused (tsv's parse, or the adapter's checks). */
	| 'swapped_fails'
	/** Stock refused; the swapped side compiled — a check Svelte's parser makes and the swap does not. */
	| 'stock_fails'
	/**
	 * Both refused, with one code or with tsv's parse failure (`js_parse_error`, the swap's code
	 * for every tsv parse failure — Svelte's specific codes are its known non-goal). Never a
	 * finding, and no output was compared (`is_graded`).
	 */
	| 'both_fail'
	/**
	 * Both refused, the swapped side past tsv's parse with a code stock did not raise: an
	 * analysis that fails differently on tsv's AST.
	 */
	| 'both_fail_differently'
	/** tsv crashed on the swapped side. */
	| 'panic';

/** The final verdict, `js_differs` resolved by the canonical comparison. */
export type Verdict =
	| Exclude<PairClass, 'js_differs'>
	/** The JS differs only in what the canonical reprint erases, or in comment position. */
	| 'cosmetic'
	/** The JS differs in code. */
	| 'differs';

/** Every verdict, in report order. */
export const VERDICTS: readonly Verdict[] = [
	'identical',
	'cosmetic',
	'differs',
	'mode_differs',
	'css_differs',
	'swapped_fails',
	'stock_fails',
	'both_fail',
	'both_fail_differently',
	'panic'
];

/** The verdicts that fail the run — each a compile-output effect of the swap. */
export const FINDINGS: ReadonlySet<Verdict> = new Set<Verdict>([
	'differs',
	'mode_differs',
	'css_differs',
	'swapped_fails',
	'stock_fails',
	'both_fail_differently',
	'panic'
]);

/**
 * Whether a component's verdicts, over every mode and target it was compiled in, say anything of
 * its output: `false` when both sides refused it each time.
 */
export const is_graded = (verdicts: readonly Verdict[]): boolean =>
	verdicts.some((verdict) => verdict !== 'both_fail');

/** The code the swap gives every tsv parse failure. */
export const TSV_PARSE_ERROR_CODE = 'js_parse_error';

/** Grade a pair of outcomes, before any canonical comparison. */
export const classify_pair = (stock: CompileOutcome, swapped: CompileOutcome): PairClass => {
	if (!swapped.ok && swapped.crash) return 'panic';
	if (stock.ok && swapped.ok) {
		if (stock.runes !== swapped.runes) return 'mode_differs';
		if (stock.css !== swapped.css) return 'css_differs';
		return stock.js === swapped.js ? 'identical' : 'js_differs';
	}
	if (stock.ok) return 'swapped_fails';
	if (swapped.ok) return 'stock_fails';
	return swapped.code === stock.code || swapped.code === TSV_PARSE_ERROR_CODE
		? 'both_fail'
		: 'both_fail_differently';
};

/** What `compile_parity --stdin` answers for a JS pair. */
export type ParityReply =
	| { parity: 'exact' | 'comment_position' }
	| { parity: 'divergent'; left: string; right: string }
	| { error: string }
	| { panic: string };

/**
 * Resolve a `js_differs` pair by its canonical comparison: parity of either kind is
 * `cosmetic`; a real difference, or a side the canonicalizer cannot read, is `differs`.
 */
export const resolve_js_differs = (reply: ParityReply): Verdict =>
	'parity' in reply && reply.parity !== 'divergent' ? 'cosmetic' : 'differs';

/**
 * Whether two successful outcomes raised different warnings — reported, never a finding. Read
 * as a multiset: the adapter re-raises the parse-time warnings it re-hosts in Svelte's
 * trigger order, but two raised at one offset can still come out in the other order.
 */
export const warnings_differ = (stock: CompileOutcome, swapped: CompileOutcome): boolean => {
	if (!stock.ok || !swapped.ok) return false;
	if (stock.warnings.length !== swapped.warnings.length) return true;
	const a = stock.warnings.toSorted();
	const b = swapped.warnings.toSorted();
	return a.some((w, i) => w !== b[i]);
};
