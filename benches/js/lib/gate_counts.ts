/**
 * Pinned gate counts — committed EXPECTED numbers for the diagnostic gates and
 * harvests, so a change in what gets graded (a gutted or refreshed suite
 * checkout, a discovery bug, a tsv behavior change, a systemic sidecar, oracle, or
 * addon failure eating a whole language) fails loudly instead of shifting inside a
 * green run. This is `scripts/validate_artifacts.ts`'s tight-bounds philosophy
 * applied to counts: every real move in a number is a deliberate, visible edit.
 *
 * Pin categories are chosen per surface — exact pins, minimums and failure-bucket pins
 * (exact two-sided `!==`). What each means, which surface takes which, and why (the
 * pinned-snapshot rule, SAFETY gating over EVERY file) is stated once in
 * docs/gate_counts.md §Semantics; the per-constant docstrings below carry only what is
 * specific to that constant. The two corpus gates' counts are not constants here: they
 * are per-source rows in the generated `corpus_format_pins.txt` / `corpus_parse_pins.txt`
 * beside this module (`corpus_pins.ts`), rewritten by each gate's own `--update`.
 *
 * Pins are enforced only on FULL runs (default suite root, `--all`, default harvest
 * source) — a subtree or filtered run legitimately grades a slice. Harvest pins fail
 * BEFORE writing, so a wrong cache never replaces a good one. `.github/workflows/check.yml`
 * runs on a clean checkout (no sibling clones), so of these only the committed-tree Rust
 * pins (fixtures_validate via the integration test, swallow_audit) execute in CI — the
 * rest are dev-machine gates at conformance/publish cadence.
 *
 * Update ritual — the full procedure is docs/gate_counts.md §Update ritual; what governs
 * THIS FILE is the shape of the note beside a constant. Record what moved as an `X → Y:`
 * attribution in the neighbours' style: which file entered or left, in which direction,
 * and what the A/B over the full corpus showed, so the next re-pin can tell a recorded win
 * from an absorbed regression. Attribution, not a changelog — dates, branch names, PR
 * numbers, commit SHAs and the change's own narrative belong in the COMMIT MESSAGE. An
 * entry whose number a corpus refresh has replaced is superseded and goes with it, and a
 * pin that enumerates its backlog states the CURRENT membership rather than a list later
 * entries correct. Re-record a moved checkout's id in `GATE_CHECKOUT_IDS` in the same
 * change — that struct is the single provenance record for what a pin was measured
 * against. Never re-pin to absorb an unexplained move; a failure-bucket-pin trip on an
 * `--all` run that also reports per-file `native format nondeterminism` or
 * empty-prettier-output errors can be the environment rather than the code
 * (benches/js/CLAUDE.md §Known Issues), so re-run before treating it as real.
 *
 * The Rust-side pins (test262 discovery + graded manifest, `fixtures_validate` fixture
 * count) live as consts in their commands — grep `REGRESSION PIN`. The as-authored
 * audits' formatted-file count is one shared const, `FIXTURES_FORMATTED_MIN` in
 * `crates/tsv_debug/src/audit/vacuity.rs`: they walk one corpus under one skip policy, so
 * a per-audit pin would only let their slack drift apart.
 */

import { CORPORA_ROOT, CORPORA_TREE } from './corpora.ts';

/**
 * The sibling checkouts the counts below were measured against, by git object: the
 * checkout's HEAD commit, or — with `tree` set — the id of that subtree at HEAD
 * (`git rev-parse HEAD:<tree>`), for a checkout whose corpus is one subtree and whose
 * other commits must not read as a corpus move. Both abbreviated; compared by prefix.
 *
 * The counts are only meaningful relative to the inputs that produced them, and an
 * upstream `package.json` version bumps only at RELEASE — so commits landing between
 * releases change the graded suite without changing the version. `pins:audit`'s version
 * check is blind to that window, so a pull inside it can leave every pin here describing
 * a suite that moved under it (docs/gate_counts.md §Why both the pins AND the checkout
 * alignment exist).
 *
 * So `pins:audit:checkouts` also compares each checkout's git object against the id recorded
 * here and WARNS on a move. That is deliberately a warning, not a failure: the count pins are the
 * gate (they fail on any real move in what's graded), and this exists to make a count-pin
 * trip *diagnosable* — "the corpus moved" vs "tsv regressed" is otherwise a reverse-
 * engineering exercise. An absent checkout is skipped, so clean machines and CI still pass;
 * a present one git can't read (not a git checkout, the pinned subtree gone, git refusing the
 * repository) warns beside the moves, naming what git said.
 *
 * `../corpora` is the real-code snapshot (`fuzdev/corpora`): every `benched` and
 * `gated` corpus entry reads one of its collections, and one object id pins them
 * all — the author's dev repos included, which as live working trees admit no pin at all
 * (an ordinary edit moves their counts, so a gate over them is a re-pin treadmill). The
 * id is its `collections/` TREE's, not a commit's: the corpus is those bytes, so a tooling
 * or doc commit in the snapshot repo leaves a byte-identical tree and must not move every
 * pin here. A snapshot refresh is a corpus move like any other: re-record the tree id
 * here, re-run the corpus gates, re-pin.
 *
 * Re-record an id in the same change that re-pins the counts it explains. The
 * harvest-derived pins named beside each checkout ({@link SVELTE_REJECTS_PIN},
 * {@link CSS_REJECTS_PIN}, {@link TS_REPO_CORPUS_PIN}, {@link TS_REPO_REJECTS_PIN},
 * {@link WPT_CSS_HARVEST_PIN}, {@link TEST262_POSITIVES_PIN}) are re-derived by
 * `npm run bench:pins:suites` — an `npm run conformance` preflight, and nothing
 * in `npm run check` — so run it in that same change rather than leaving the move
 * for the conformance cadence to find (docs/gate_counts.md §Where the numbers live);
 * {@link SVELTE_STYLES_BLOCKS_PIN} rides `bench:harvest:svelte-styles` the same way.
 *
 * `pins` is graded by `gate_counts_test.ts`: every pin exported here must be named
 * (or glob-matched) by some checkout, and every name here must exist — so a new pin
 * cannot land without saying which checkout it was measured against, and a rename
 * cannot leave a ghost.
 *
 * `commit` (full SHA) names a commit of a `tree`-pinned checkout whose subtree IS `hash`,
 * for a consumer that has to FETCH the checkout rather than find it beside the repo — a
 * tree id cannot be fetched, a commit can. The PGO pipeline (`scripts/pgo/pgo.ts
 * corpora`) shallow-fetches it in the release workflow and refuses a checkout whose
 * `HEAD:<tree>` or `<commit>:<tree>` is any other tree, so a refresh that re-records
 * `hash` without moving `commit` fails there and in a local `npm run build:pgo`.
 */
export const GATE_CHECKOUT_IDS: Record<
	string,
	{ hash: string; tree?: string; commit?: string; pins: readonly string[] }
> = {
	// The real-code snapshot: every snapshot-tier corpus entry (`benched`, `gated`), so
	// every corpus pin plus the styles harvest measured over the perf view. Pinned by its
	// `collections/` tree (see above); what each collection vendors is its manifest.
	[CORPORA_ROOT]: {
		tree: CORPORA_TREE,
		hash: '1a14f15ac',
		commit: 'dce40bd21d5e14fb13246db0ee730120f137cbb8',
		pins: [
			'corpus_format_pins.txt',
			'corpus_parse_pins.txt',
			'SVELTE_STYLES_BLOCKS_PIN',
			'STRIP_CORPUS_PINS',
			'IMPORTS_CORPUS_PINS'
		]
	},
	// `../svelte` feeds the conformance view alone (its `tests` tree); its
	// `packages/svelte/src` is the snapshot's `svelte` collection.
	'../svelte': {
		hash: 'f9cc0975c',
		pins: ['SVELTE_FIXTURES_PINS', 'SVELTE_REJECTS_PIN', 'CSS_REJECTS_PIN']
	},
	'../acorn-typescript': { hash: '923b213', pins: ['TS_FIXTURES_PINS'] },
	'../typescript': {
		hash: '637d5746b',
		pins: ['TS_REPO_PINS', 'TS_REPO_CORPUS_PIN', 'TS_REPO_REJECTS_PIN']
	},
	// Both prettier suites are Svelte-language inputs in the conformance view —
	// prettier's `tests/format/html` and the plugin's `test` are `.html` files the
	// loader reads as Svelte — so both feed {@link SVELTE_REJECTS_PIN} as well as
	// the CSS and corpus pins: of its 148 rejects, 43 come from ../prettier and 7
	// from ../prettier-plugin-svelte. A pin lists EVERY checkout it was measured
	// over, not just the one it is named after; `gate_counts_test.ts` grades that
	// each pin names at least one, which cannot see a missing second.
	'../prettier': {
		hash: '8a71c996d',
		pins: [
			'SVELTE_REJECTS_PIN',
			'CSS_REJECTS_PIN',
			'PRETTIER_JSX_PIN',
			'corpus_format_pins.txt',
			'corpus_parse_pins.txt'
		]
	},
	'../prettier-plugin-svelte': {
		hash: '183298a',
		pins: ['SVELTE_REJECTS_PIN', 'corpus_format_pins.txt', 'corpus_parse_pins.txt']
	},
	// The two suite-only checkouts: no version file to align, so their harvest
	// stamps are the only other place the commit is recorded — listed here so
	// `pins:audit:checkouts` names them when they move, like every other input.
	'../wpt': { hash: 'c331d056e', pins: ['WPT_CSS_HARVEST_PIN', 'CSS_REJECTS_PIN'] },
	'../test262': { hash: '9adf3c0c2', pins: ['TEST262_POSITIVES_PIN', 'TEST262_NEGATIVES_PIN'] }
};

/** Exact expected counts for a fixtures parse-conformance gate (`lib/fixtures_gate.ts`). */
export interface GatePins {
	/** Suite inputs discovered under the default root. */
	scanned: number;
	/** Both-accept count — also catches an oracle collapse (everything "parity") that `scanned` can't see. */
	both_accept: number;
	/**
	 * Over-acceptance count (tsv accepts, the oracle rejects) — the deferred
	 * early-error frontier.
	 *
	 * A *finding* here is not gated (that is the deliberate deferral), but the COUNT
	 * is, because nothing else moves when the frontier grows: a new over-acceptance
	 * comes out of `parity` (both rejected, now only the oracle does), leaving both
	 * `scanned` and `both_accept` untouched. Without this pin the one direction the
	 * gate is *supposed* to tolerate is also the one direction it cannot see, so tsv
	 * could drift into accepting more of the oracle's parse errors release after
	 * release with every gate green. Lower it deliberately when a gap is closed.
	 */
	over_acceptance: number;
}

/** conformance:svelte-fixtures — `scanned` suite inputs + `both_accept`; provenance in `GATE_CHECKOUT_IDS`. */
export const SVELTE_FIXTURES_PINS: GatePins = {
	// `scanned` counts the checkout's graded `.svelte` inputs, which move without the declared
	// version moving — the version-window this file's header describes.
	//
	// 3406 → 3445 scanned, 3308 → 3350 both-accept, 17 → 16 over-acceptance: the checkout
	// moved to the oracle's own release tag, adding 39 graded inputs, and the oracle moved
	// with it. That retired the one oracle-skew over-acceptance (`css-nth-of-minified`, a fix
	// the checkout carried ahead of the pinned oracle) and turned the two
	// namespaced-type-selector inputs (`svg|*`, `*|*`) from parity rejects into both-accepts,
	// once tsv parsed them too.
	//
	// 16 → 13 over-acceptance: the root-only meta tag rule (`svelte_meta_duplicate` /
	// `svelte_meta_invalid_placement`) is a parse error in tsv as it is in the oracle, so
	// `compiler-errors/samples/window-{duplicate,inside-block,inside-element}` are parity
	// rejects.
	//
	// 3445 → 3469 scanned, 3350 → 3372 both-accept: the checkout and the oracle moved together
	// to the next release tag, adding 24 graded inputs. Two are that release's own new parse
	// errors — a second `{:else}`, and an `{:else if}` after an `{:else}`
	// (`compiler-errors/samples/{each-block-duplicate-else,if-block-else-before-else-if}`) —
	// which tsv rejects too, so they are parity rejects; the other 22 parse in both.
	//
	// 3469 → 3470 scanned, 3372 → 3373 both-accept: the checkout moved two commits past the
	// oracle's release tag (the declared version unchanged — the version window this file's
	// header describes), adding one graded input,
	// `runtime-runes/samples/async-fork-discard-after-in-check/main.svelte`, which both parse;
	// the pull's other commit touched no suite input. Over-acceptance unchanged.
	//
	// 3470 → 3511 scanned, 3373 → 3414 both-accept: the checkout and the oracle moved together
	// to the next release tag, adding 41 graded inputs, all of which parse in both (the
	// release's only compiler change is a11y warnings, past the parse). Over-acceptance
	// unchanged.
	//
	// 3511 → 3514 scanned, 3414 → 3416 both-accept: the checkout moved ten commits past the
	// oracle's release tag (the declared version unchanged), adding three graded inputs. Two
	// runtime samples (`runtime-runes/samples/{async-save-foreign-microtask-mutation-nested,
	// error-boundary-hydrate-skip}`) parse in both; the third,
	// `parser-modern/samples/generic-snippet-arrow-function` — an arrow function type inside
	// a snippet's type parameters (`{#snippet f<T extends () => void>(v: T)}`) — is the
	// suite's fixture for a parser fix the pinned oracle predates, so the oracle rejects it,
	// and tsv rejects it too (its snippet-generic matcher mirrors the oracle's naive `<`/`>`
	// count, which the arrow's `>` closes), so it is a parity reject. When the oracle moves to
	// the release carrying the fix, tsv's matcher must follow it (a `>` after `=` does not
	// close), or this input becomes an over-rejection. Over-acceptance unchanged.
	//
	// 13 → 8 over-acceptance: `<svelte:options>`' value checks (Svelte's `read_options`) are
	// parse errors in tsv as they are in the oracle, so `validator/samples/{namespace-invalid,
	// namespace-non-literal,tag-invalid,tag-non-string,tag-reserved}` are parity rejects.
	//
	// 8 → 7 over-acceptance: component names follow Svelte's component-name regex, so
	// `compiler-errors/samples/component-invalid-name` (`<Components[1] />`) is a parity reject.
	scanned: 3514,
	both_accept: 3416,
	over_acceptance: 7
};

/** conformance:ts-fixtures — provenance in `GATE_CHECKOUT_IDS` (../acorn-typescript, oracle @sveltejs/acorn-typescript). */
export const TS_FIXTURES_PINS: GatePins = { scanned: 226, both_accept: 202, over_acceptance: 8 };

/**
 * conformance:ts-repo — provenance in `GATE_CHECKOUT_IDS` (../typescript); the buckets and what
 * each pin guards: docs/conformance_tsc.md.
 *
 * `scanned` single-file cases + `accept_parity` (tsv accepts, tsc's baselines call the file
 * valid). A rise in `accept_parity` on the pinned corpus is a parity gain, not a suite refresh; a
 * drop is USUALLY a regression — but read the other buckets before treating it as one, because it
 * counts only the agreeing-ACCEPT half. A file leaving for `parity reject` — tsv learning to refuse
 * something tsc's baseline refuses too — drops this number with agreement unchanged; only which
 * side of it moved. The two `unexpected` buckets staying 0 is the reading that settles it, since
 * those are where a real over-rejection lands.
 *
 * `scanned` includes the `.d.ts` cases, which this gate grades (`DECLARATIONS` in
 * `diagnostics/ts_repo_compare.ts` argues why, and why the bench harvest does not).
 *
 * The two `over_acceptance_*` pins (tsv accepts, tsc's baseline says invalid) guard the axis the
 * first two cannot see. `scanned` and `accept_parity` together fix how many files tsv accepts
 * *among the tsc-valid ones*; the reject / over-accept / beyond-acorn split of the remainder is
 * free. So a parser WIDENING — a fix that also starts accepting something tsc rejects — moves only
 * these numbers, and without a pin nothing anywhere reports it. That is the standing hazard of
 * every over-rejection fix: the new acceptance arrives unguarded. The split is by tsc's OWN
 * PARSER, run live over the file: `_parser` is what tsc's parser refuses and tsv takes (each one
 * a question for the grammar line — a production tsv should also refuse, or a recovery-only reject
 * tsv is right to defer); `_checker` is what tsc's parser accepts and its checker-side grammar
 * checks refuse (the deferred early-error posture by design — a rise there is policy, not a bug,
 * but still a decision). A `TS1xxx` code in a baseline is NOT proof of a parser rejection: the
 * range spans parser and checker (TS1036 ambient statements, TS1040 ambient `async`, TS1206
 * decorator placement are all checker-raised), which is why the live parser is asked rather than
 * the code range.
 *
 * `units_scanned` + `units_accept_parity`: the multi-file tests' `@filename` units, graded only
 * where the test's baselines carry no grammar error at all (a `TS1xxx` cannot be attributed to
 * one unit), so a unit is either accept-parity or an over-rejection — no over-acceptance or
 * reject-parity axis exists there. Pinned separately from the single-file counts because the
 * population is a different thing: `units_scanned` moves when the harness split or the
 * unit-language rule moves, which the single-file `scanned` cannot see.
 *
 * 7853 → 7858 `units_accept_parity`: the five `parserArrowFunctionExpression{8..12}.ts`
 * `fileTs.ts` units left `BEYOND_ACORN_KNOWN_GAPS` when tsv adopted tsc's rule for a
 * parenthesized arrow's return type in a conditional's consequent (`a ? (b) : c => d`
 * is `a ? b : (c => d)`; the annotation is kept only when a second `:` follows the
 * arrow) — conformance_svelte_ts.md §TypeScript Corrections.
 *
 * 12284 → 12283 `accept_parity`: a net of one from the for-head target rule moving to
 * tsc's checker line — `referenceSatisfiesExpression.ts` (a bare cast target in a
 * for-of head) joined parity, while `propertyAccessChain.3.ts` and
 * `elementAccessChain.3.ts` left it, their optional-chain for-heads (TS2780 / TS2781)
 * now rejected and sanctioned under `grammar` — conformance_svelte_ts.md §TypeScript
 * Corrections, the cast_target_for_head entry.
 *
 * 12283 → 12282 `accept_parity`: `parserForStatement4.ts` (`for (a = 1 in b)`) left it
 * for the `grammar` sanctions when the whole target of an `=` / for-head stopped
 * converting to an `AssignmentPattern` — a node that exists only as a pattern child,
 * so the head had no wire shape (acorn rejects it too); every other bucket unmoved.
 *
 * 20 → 19 `over_acceptance_parser`: `castOfYield.ts` (`<number> yield 0`, TS1109) left it
 * for reject parity — it got better — when a bare `yield` or arrow function stopped being
 * accepted as an operand (an `AssignmentExpression` is no `UnaryExpression`); the full-corpus
 * A/B moved no other TypeScript file, and every other bucket is unmoved.
 *
 * 12282 → 12284 `accept_parity`: `usingDeclarationsInFor.ts` and
 * `awaitUsingDeclarationsInFor.ts` joined it from the beyond-acorn known gaps when a
 * `using` / `await using` declaration became a C-style for-head init — the
 * `LexicalDeclaration` production `let` already took there (conformance_svelte_ts.md
 * §TypeScript Corrections, the for_head_c_style entry); every other bucket unmoved.
 *
 * 467 → 468 `over_acceptance_checker`: `usingDeclarationsInForOf.4.ts` left reject
 * parity when a C-style head's using declaration could bind `of` (`for (using of =
 * null;;)`) — tsc's parser takes all three of its heads, and the baseline's one error
 * is the checker's TS1155 on `for (using of;;)`, the missing initializer tsv defers
 * like `const x;`'s (conformance_svelte_ts.md §TypeScript Corrections, the
 * for_head_c_style_of_binding entry); every other bucket unmoved.
 *
 * 19 → 16 `over_acceptance_parser`: `incrementAndDecrement.ts` (`x++ = 4`),
 * `awaitUsingDeclarations.4.ts` (`await using [a] = null`, read as `await (using[a])`)
 * and `privateNameInInExpressionTransform.ts` (`'prop' in v = 10`) left it for reject
 * parity — each TS1005 in tsc's parser — when a bare operator expression stopped being
 * accepted as an assignment's left (no `LeftHandSideExpression` derives it; conformance_svelte_ts.md
 * §TypeScript Corrections, the non-simple assignment target entry). A head-vs-new parse A/B
 * over all of tests/cases moved no other file, and every other bucket is unmoved.
 *
 * 468 → 467 `over_acceptance_checker`: `decoratorOnClassConstructor1.ts`
 * (`@dec constructor() {}`, TS1206) left it for reject parity when a decorated
 * constructor implementation became a parse error, as acorn's; every other bucket
 * unmoved.
 *
 * 16 → 14 `over_acceptance_parser`: `classExtendingPrimitive.ts` and
 * `classExtendingPrimitive2.ts` (`class C4a extends void {}`, TS1109) left it for reject
 * parity when `void` stopped reading as a name at a primary (it is the unary operator,
 * an ECMAScript ReservedWord); every other bucket unmoved.
 *
 * 467 → 485 `over_acceptance_checker`: eighteen files left reject parity when a class
 * member's modifiers became one order-free, repeat-folding run, as tsc's `parseModifiers`
 * reads them — each baseline's error is the checker's order (TS1029) or repeat (TS1028,
 * TS1030) rule: `multipleClassPropertyModifiers.ts`, `staticMustPrecedePublic.ts`,
 * `classAbstractMixedWithModifiers.ts`, `privateNameStaticMethodAsync.ts`,
 * `override5.ts`, `override7.ts`, `overrideKeywordOrder.ts`,
 * `parserConstructorDeclaration6.ts`, `parserAccessibilityAfterStatic{1,7,10}.ts`,
 * `parserMemberAccessorDeclaration{7,9}.ts`, `parserMemberFunctionDeclaration{1,3}.ts`,
 * `parserMemberVariableDeclaration{1,3}.ts` and `Protected6.ts` (conformance_svelte_ts.md
 * §TypeScript Corrections, the class-member modifier entry); every other bucket unmoved.
 *
 * 12284 → 12283 `accept_parity`: `nullishCoalescingOperator5.ts` (`a ?? b || c`, the
 * checker's TS5076, outside the parser codes this gate reads) left it for the `grammar`
 * sanctions when an unparenthesized `||` / `&&` operand of `??` became a parse error, as
 * acorn's — the `CoalesceExpression` production excludes it (conformance_tsc.md
 * §The reject-vs-defer line); every other bucket unmoved.
 *
 * 485 → 477 `over_acceptance_checker`: eight files left it for reject parity when grammar-level
 * mistakes tsc's checker reports became parse errors, as acorn's — a second `default:`
 * (`switchStatementsWithMultipleDefaults1.ts`, TS1113), a destructuring declaration with no
 * initializer (`declarationWithNoInitializer.ts`, `emptyVariableDeclarationBindingPatterns02_{ES5,
 * ES5iterable,ES6}.ts`, `noImplicitAnyDestructuringVarDeclaration.ts`, TS1182), and a `using`
 * declaration as a single-statement body (`usingDeclarations.10.ts`, `awaitUsingDeclarations.10.ts`,
 * TS1156). 7858 → 7857 `units_accept_parity`: `importHelpersInAmbientContext.ts`'s `a.d.ts` unit
 * (`export var { a, ...x } : Foo;`, ambient only by its `.d.ts` name) left it for the
 * `declaration_file` sanctions — tsv has no declaration mode (conformance_tsc.md §The
 * reject-vs-defer line); every other bucket unmoved.
 *
 * 477 → 478 `over_acceptance_checker`: `sourceMapValidationDecorators.ts` left reject parity
 * when a decorated rest parameter became accepted, as tsc's parser accepts it (its baselines
 * hold only the checker's TS1239 and TS2564); every other bucket unmoved.
 */
export const TS_REPO_PINS = {
	scanned: 13708,
	accept_parity: 12283,
	over_acceptance_parser: 14,
	over_acceptance_checker: 478,
	units_scanned: 7874,
	units_accept_parity: 7857
};

/**
 * bench:harvest:svelte-styles — EXACT extracted `<style>` block count over the perf
 * view, i.e. the `.svelte` files of the `../corpora` snapshot's benched (third-party)
 * collections. Pure input material (not a tsv success count), and pinned like the suite
 * harvests: the source is a pinned snapshot, so a move is a snapshot refresh (re-pin with
 * the new `collections/` tree id), a collection joining or leaving the bench, or a broken
 * extraction, and the harvest fails BEFORE writing so a wrong cache never replaces a good
 * one. Stamped on the snapshot's `collections/` tree id and the perf view's entry list
 * (`lib/harvest_stamp.ts`). Measured at ../corpora `collections/` 1a14f15ac.
 *
 * 643 → 345: the bench becomes third-party code alone. The author's own collections leave
 * the perf view, taking their 316 blocks (cosmicplayground 92, zzz and fuz_ui 48 apiece,
 * earbetter 31, the rest from the other fuz repos and ryanatkn.com), and three of the
 * collections that join it carry blocks: threlte 11, xyflow 5, bits-ui 2 (shadcn-svelte and
 * skeleton have none; runed, daisyui and open-props no `.svelte` at all). The third-party
 * collections already benched move none (svelte-ux's `lang="postcss"` blocks stay skipped).
 */
export const SVELTE_STYLES_BLOCKS_PIN = 345;

/**
 * strip:corpus — exact counts over the strippable TypeScript of the `gates` view's snapshot
 * tiers (`benches/js/strip_corpus.ts`): `files` graded and `refusals`, the files tsv refuses
 * as ts-blank-space does. A move in `files` is a snapshot refresh, a collection joining a
 * tier, or a broken filter; `refusals` moves with the snapshot, or with a verdict change on
 * both sides at once (a ts-blank-space bump), the one move the per-file agreement cannot
 * see. Measured over ../corpora `collections/`, ts-blank-space 0.10.1.
 *
 * files 4852 → 4844: fuz_mastodon leaves the corpus, taking its 8 strippable files.
 *
 * files 4844 → 5719, refusals 175 → 182: a whole-snapshot refresh to upstream HEADs.
 * The growth is mostly storybook (+324), fuz_app (+221), zzz (+106) and layerchart
 * (+89). The new refusals are new files, both sides agreeing: storybook +6
 * (`ParameterProperty`) and layerchart +1 (`TypeAssertion`).
 *
 * files 5719 → 5707: a personal-site collection leaves the snapshot, taking its 12
 * strippable files (none refused); the ryanatkn.com and docs.fuz.dev refreshes move none.
 *
 * files 5707 → 6954, refusals 182 → 190: eight third-party collections join the snapshot,
 * adding their strippable files (threlte 418, bits-ui 279, skeleton 178, shadcn-svelte 145,
 * xyflow 122, runed 105; daisyui and open-props carry none). The new refusals are new files,
 * both sides agreeing: xyflow +5 and threlte +2 (`Enum`), runed +1 (`ParameterProperty`).
 */
export const STRIP_CORPUS_PINS = { files: 6954, refusals: 190 };

/**
 * imports:corpus — exact counts over the JS/TS-family files and Svelte components of the
 * `gates` view's snapshot tiers (`benches/js/imports_corpus.ts`): `files` graded and
 * `records`, the import records tsv collects over them. A move in `files` is a snapshot
 * refresh, a collection joining a tier, or a broken filter; `records` moves with the
 * snapshot, or with a record rule changing on both sides at once (an oxc-parser bump), the one
 * move the per-file agreement cannot see. Measured over ../corpora `collections/`,
 * oxc-parser 0.156.0.
 *
 * files 8657 → 8619, records 42592 → 42495: a personal-site collection leaves the
 * snapshot, taking its 37 files, and the docs.fuz.dev refresh deletes one component
 * (`docs/library/+page.svelte`); the ryanatkn.com refresh moves no file.
 *
 * files 8619 → 11066, records 42495 → 52434: eight third-party collections join the
 * snapshot, each file and record new — threlte 602 files / 2356 records, shadcn-svelte
 * 563 / 1869, bits-ui 507 / 2459, skeleton 485 / 2426, xyflow 174 / 548, runed 105 / 277,
 * open-props 11 / 4 (daisyui is CSS alone). No file the corpus already held moves.
 */
export const IMPORTS_CORPUS_PINS = { files: 11066, records: 52434 };

/**
 * bench:harvest:wpt — exact `<style>` blocks from the default `../wpt/css`. Measured
 * 2026-09-22: ../wpt at c331d056, the same checkout as the previous 22,310 — the move is
 * the harvest's own: it now skips `<style>` tags inside `<script>` blocks — 202 of them,
 * JS string literals rather than stylesheets, 183 of which the cache had been writing
 * (the rest were duplicates or empty, skipped either way).
 */
export const WPT_CSS_HARVEST_PIN = 22_127;

/**
 * bench:harvest:test262 — exact expected-positive files in the cache list. Measured 2026-09-08: ../test262 at 9adf3c0c (48,274 graded).
 * Mirrors the Rust `POSITIVE_PASSED_PIN` (crates/tsv_debug/src/cli/commands/test262.rs) that the
 * `conformance:test262` release gate enforces — same positive count, keep the two in lockstep on a test262 pull.
 */
export const TEST262_POSITIVES_PIN = 43_739;

/**
 * bench:harvest:test262 — exact expected-NEGATIVE files in the negatives list: the graded tests whose
 * `negative:` front-matter names the parse phase, the conformance report's test262 reject set. Measured
 * 2026-12-04 from the manifest of ../test262 at 9adf3c0c (48,274 graded): 198 of them module-flagged, 322
 * strict scripts the list marks for a `"use strict"` prefix. test262's metadata does not tell a grammar
 * error from an early error, so this set holds both — the report labels it so.
 */
export const TEST262_NEGATIVES_PIN = 4_535;

/**
 * bench:harvest:ts-repo — exact size of the tsc-corpus VALID list: single-file
 * `.ts` under `../typescript/tests/cases/{conformance,compiler}` that both tsc's
 * parser and tsc's own `.errors.txt` baselines call well-formed. Measured
 * 2026-08-09: ../typescript at 637d5746b, oracle tsc 6.0.3, over 9,414 single-file
 * `.ts`. A move means a checkout pull, a tsc bump, or a grading change in
 * `harvest_ts_repo.ts` — re-pin deliberately, never absorb. The full bucket
 * breakdown is the harvest's own final line, not repeated here: a hand-copied
 * tally goes stale silently, which is the failure this pin exists to prevent.
 */
export const TS_REPO_CORPUS_PIN = 8_097;

/**
 * bench:harvest:ts-repo — exact size of the tsc-corpus REJECTS list (files tsc's
 * PARSER rejects), the corpus `diagnostics/ts_repo_over_acceptance.ts` grades
 * over, and the conformance report's tsc reject set (`lib/reject_sets.ts`). Same measurement as {@link TS_REPO_CORPUS_PIN}. Deliberately NOT a corpus
 * entry: accepting these is the failure, so folding them into a coverage
 * denominator would score permissiveness as fidelity.
 */
export const TS_REPO_REJECTS_PIN = 519;

/**
 * bench:harvest:prettier-jsx — exact count of the conformance view's Prettier `.js`
 * fixtures that Prettier's own babel parser reads as JSX (`ast_has_jsx`), the
 * out-of-scope set the view drops. Measured 2026-12-06: ../prettier at 8a71c996d (its
 * 3.10.2 tag), oracle prettier@3.10.2, 42 of the 822 JS-suite files the validity filter
 * keeps.
 *
 * 39 → 42: the ../prettier checkout moved to its 3.10.2 tag. The suite gained JSX inputs in
 * `class-comment/superclass-2.js` and `nullish-coalescing/comments.js` (new files) and
 * `ignore/semi/asi.js` (an existing file that gained a JSX case); twelve other entries were
 * renamed with their directories (`arrows/` → `arrow-function/`, `yield/` →
 * `yield-exprsssion/`, …) and stayed JSX.
 *
 * Fewer = the oracle stopped seeing JSX (a broken import, or babel's JSX plugin off);
 * more = it started reading plain JS as JSX — either way the cache would move a
 * number every parser shares. Re-derived by `bench:pins:suites` (see there).
 */
export const PRETTIER_JSX_PIN = 42;

/**
 * bench:harvest:svelte-rejects — exact reject count. Measured 2026-12-06: ../svelte
 * at f9cc0975c, ../prettier at 8a71c996d (its 3.10.2 tag), ../prettier-plugin-svelte at
 * 183298a, oracle svelte@5.57.3, 148 of the conformance-view Svelte files.
 * Fewer = the svelte/compiler oracle stopped rejecting (broken import/config);
 * more = it started rejecting wholesale — either way the cache would corrupt the
 * published coverage number. Re-derived by `bench:pins:suites` (see there).
 *
 * Moves with THREE checkout commits in {@link GATE_CHECKOUT_IDS}, not just the
 * one it is named after: the Svelte-language conformance corpus is the svelte
 * suite plus both prettier suites' `.html` (which the loader reads as Svelte), and
 * the split of the 148 is 98 / 43 / 7. The harvest stamps all three, so a pull of
 * any of them re-grades this pin rather than leaving it describing the previous
 * corpus.
 *
 * 145 → 142: the oracle moved to svelte@5.57.0, whose CSS parser accepts namespaced
 * type selectors (`svg|*`, `*|*`) and `nth-child`'s `of` with no whitespace after it —
 * the suite's own fixtures for those fixes (`css/samples/namespaced-type-selector`,
 * `print/samples/css-namespaced-type-selector`, `parser-modern/samples/css-nth-of-minified`)
 * left the list. The same pull's 47 new suite inputs all parse.
 *
 * 142 → 144: the oracle moved to svelte@5.57.2, which rejects a block continuation landing
 * on a slot already taken — a second `{:else}`, an `{:else if}` after an `{:else}` — where
 * it used to overwrite the first branch. The suite's two fixtures for that error
 * (`compiler-errors/samples/each-block-duplicate-else`, `…/if-block-else-before-else-if`)
 * joined the list; the pull's other new suite inputs all parse.
 *
 * 144 → 145: the ../svelte checkout moved past the oracle's release tag (oracle unchanged)
 * and gained `parser-modern/samples/generic-snippet-arrow-function`, the suite's fixture for
 * a parser fix (arrow function types inside a snippet's type parameters) the pinned oracle
 * predates, so the oracle rejects it. It leaves the list once the oracle moves to the release
 * carrying the fix; the pull's other new suite inputs parse.
 *
 * 145 → 148: the ../prettier checkout moved to its 3.10.2 tag, whose suite gained
 * `html/cdata/` (`adjacent`, `multiline`, `nested`) — `<![CDATA[…]]>` in HTML content,
 * which svelte/compiler rejects. No existing reject left the list.
 */
export const SVELTE_REJECTS_PIN = 148;

/**
 * The conformance CSS corpus's REJECT count — files `svelte/compiler`'s `parseCss`
 * refuses — which `diagnostics/css_over_acceptance.ts` grades every `parse/css`
 * tool over. Deterministic given the inputs that build the corpus: the ../prettier,
 * ../svelte AND ../wpt checkout commits ({@link GATE_CHECKOUT_IDS} — the svelte
 * suite ships `.css` files of its own, so this pin moves with that checkout exactly
 * as {@link SVELTE_REJECTS_PIN} does), and the svelte oracle version.
 * {@link WPT_CSS_HARVEST_PIN} is one more input but NOT a substitute for ../wpt's
 * commit: it is a file COUNT, and an edit to an existing wpt test moves the content
 * this pin reads without moving it.
 *
 * Unlike {@link SVELTE_REJECTS_PIN} this list filters NOTHING — `parseCss` is not
 * a validity oracle in either direction (it accepts malformed CSS and rejects
 * valid modern CSS it doesn't implement), so excluding its rejects would drop
 * files tsv also fails and flatter tsv's own coverage. The list exists to give
 * the CSS surface the over-acceptance axis coverage can't show, and the pin is
 * what makes the reference row's grammar moving VISIBLE instead of silently
 * reshaping the published `parse/css` numbers.
 *
 * Derived LIVE from the corpus rather than from a harvest cache (nothing else
 * consumes the list), but graded and STAMPED like the harvests: `npm run
 * css:over-acceptance:pin` is a `bench:pins:suites` leg, so it is re-derived on
 * the same cadence as its siblings; the full `css:over-acceptance` profile grades it
 * too, and stamps the same three checkout commits. Measured 2026-12-06: ../prettier at
 * 8a71c996d (its 3.10.2 tag), ../svelte at f9cc0975c, ../wpt at c331d056e, oracle
 * svelte@5.57.3, 207 of the conformance-view CSS files (the count held across the ../svelte
 * pull past that release, which added no CSS file, and across the ../prettier move to its
 * 3.10.2 tag, whose new and edited CSS inputs all parse).
 *
 * 229 → 207 with no checkout or oracle moving: the conformance view's own filters
 * tightened. The Prettier CSS suite lost its front-matter (`css/yaml/`, all but the
 * one file whose fence never closes — no front matter by Prettier's rule, and
 * parseCss accepts it) and range-marker fixtures (`lib/prettier_fixtures.ts`), nine
 * of them rejects, and the
 * wpt harvest stopped lifting `<style>` tags out of `<script>` strings
 * ({@link WPT_CSS_HARVEST_PIN}), thirteen of those rejects. Every file that left was
 * invalid for every parser by construction, so the remaining rejects are the
 * oracle's verdicts on stylesheets.
 *
 * 240 → 229: the oracle moved to svelte@5.57.0, the same CSS-parser fixes that moved
 * {@link SVELTE_REJECTS_PIN} (a single upstream fix lands in both counts, so a change that
 * moves one of these pins should expect to move the other). The eleven that left are
 * `css/samples/namespaced-type-selector/expected.css` and ten wpt-css files, each a
 * namespaced universal selector or an `nth-child` `of` glued to its selector
 * (`css-shadow/css-scoping-shadow-host-namespace`, `selectors/is-default-ns-*`,
 * `selectors/not-default-ns-*`, `selectors/nth-child-of-universal-selector`, …). The
 * checkout's one new CSS file parses.
 */
export const CSS_REJECTS_PIN = 207;
