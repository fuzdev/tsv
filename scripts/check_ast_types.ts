/**
 * Drift check for `crates/tsv_wasm/types/tsv_ast.d.ts`.
 *
 * The `.d.ts` is generated from the AST schema table (`ast_schema.ts`), and `schema_audit`
 * holds the table to every object tsv's writers emit over the fixtures. This gate is the other
 * side: it types real wire — tsv's live output and the canonical parser's committed one —
 * against the generated declarations, so a member type the table spells wrong (a union missing
 * an alternative, a literal too narrow) fails here. It asks three questions, and they fail for
 * different reasons:
 *
 * **A — writer conformance.** Invoke `tsv parse` on a curated set of snippets and type each
 * JSON output as a literal. TypeScript's excess-property checking on object literals catches
 * both directions of drift on the shapes those snippets reach: a field the `.d.ts` is missing
 * ("may only specify known properties"), and one it requires that the converter does not emit
 * ("Property 'X' is missing"). Type renames and value-type changes fall out the same way.
 * This arm grades the LIVE writer, so it is the one that fails the moment a `write_*` changes.
 *
 * **B — wire-type coverage.** Every `type` discriminant present anywhere in the committed
 * fixture wire must name an entry of the AST schema table (`crates/tsv_wasm/types/tsv_ast_schema.json`,
 * which generates the `.d.ts`): one the `.d.ts` declares, or one a `data` field's
 * `discriminators` name as data rather than a node. This is the
 * cheap arm and the one with the widest reach: a set difference, no type-checking involved. It
 * exists because arm A can only be as right as its samples are broad — `LogicalExpression`
 * (`a && b`, one of the commonest nodes in JS) was absent from the `.d.ts` entirely while this
 * gate was green, because no curated snippet contained a short-circuit operator.
 *
 * **C — fixture-corpus conformance.** Arm A over inputs nobody curated: a computed minimal
 * cover of the fixture tree's `expected*.json` — every discriminant the corpus contains, in
 * as few files as possible — typed against the same `.d.ts`. Two things make this stronger
 * than arm A rather than more of it. The committed `expected.json` is the CANONICAL parser's
 * output (`fixtures_update_parsed` regenerates it from Svelte / acorn-typescript /
 * `parseCss`), so this arm grades the `.d.ts` against the ORACLE, not against tsv's opinion
 * of itself; and its inputs are the whole corpus rather than a sample list, so a shape no one
 * thought to curate is still graded. `expected_ours.json` takes precedence where a fixture
 * declares a parser divergence — there tsv's wire is the contract. Every file is read in tsv's
 * module dialect first (`normalize_oracle_dialect`): the oracles spell the import/export nodes
 * two ways, the `.d.ts` types the one full ESTree shape tsv emits, and a raw oracle file would
 * fail it on keys that are no difference.
 *
 * Arms A and C share one generated file and one `tsc` invocation (`tsconfig.ast_types.json`:
 * strict, no ambient types, the file and the `.d.ts` it imports alone). Both embed a JSON wire
 * as the npm tree it decodes to (`npm_tree_literal`), since that tree is what the `.d.ts`
 * types: identical but for a regex or BigInt literal's `value`, acorn's `RegExp` / `bigint`
 * where the wire spells `{}` / digits.
 *
 * ⚠️ **Arm B is a NAME check, not a reachability check.** It reads a discriminant where the
 * walk meets it, keyed apart in the CSS tree (`css:Block` is not the JS comment `Block`), but
 * it does not ask whether a position may hold it: a DATA key spelled `"type"` reads as a
 * discriminant (`Boolean`, from the evaluated `<svelte:options customElement>` props config),
 * which is why the table names it on the field that holds it. Arm C is what actually walks the
 * typed paths. The two are complementary in the usual way: B is broad and shallow, C is narrow
 * and deep.
 *
 * Its reach: the checkout read-only (the fixtures, the table and the `.d.ts`), `scripts/` read-write (the
 * generated file, removed when it passes and left for inspection when it fails), and two
 * programs run in the checkout, its `target/corpus/tsv` and `node_modules/.bin/tsc`
 * (`CheckAstTypesDeps`, built by `scripts/roots/check_ast_types.ts`).
 */

import type { FsDir, FsReadDir } from '@fuzdev/gro/fs.ts';
import type { SpawnProgram } from '@fuzdev/gro/spawn.ts';

import { acorn_literal_value } from '../benches/js/lib/js_values.ts';
import { normalize_oracle_dialect } from '../benches/js/lib/oracle_dialect.ts';
import { AST_SCHEMA_PATH, type AstSchema, is_alias, parse_ast_schema } from './ast_schema.ts';

/** What `run_check_ast_types` reaches. */
export interface CheckAstTypesDeps {
	/** The checkout, read for the fixtures and the table, and the programs' working directory. */
	checkout: FsReadDir;
	/** The checkout's `scripts/`, where the generated file is written. */
	scripts: FsDir;
	/** The checkout's `target/corpus/tsv` (`AST_TYPES_TSV_BIN`). */
	tsv: SpawnProgram;
	/** `tsc`, its output inherited, run over `AST_TYPES_TSCONFIG`. */
	tsc: SpawnProgram;
}

interface Sample {
	name: string;
	source: string;
	parser: 'typescript' | 'css' | 'svelte';
	type: 'Program' | 'StyleSheetFile' | 'Root';
	/** Parse goal for a `typescript` sample; omitted means the `module` default. */
	source_type?: 'script' | 'module';
}

const samples: Sample[] = [
	{
		name: 'ts_var_with_type_annotation',
		source: 'const x: number = 1;\nlet y = "two";',
		parser: 'typescript',
		type: 'Program'
	},
	{
		name: 'ts_optional_and_predicate_methods',
		source: [
			'abstract class A {',
			'	abstract m?(): void;',
			'}',
			'declare class C {',
			'	isA?(x: unknown): x is A;',
			'	g<T>(x: T): T;',
			'}'
		].join('\n'),
		parser: 'typescript',
		type: 'Program'
	},
	{
		name: 'ts_function_class_import',
		source: [
			'import { foo } from "./bar";',
			'export function add(a: number, b: number): number {',
			'	return a + b;',
			'}',
			'class C<T> extends Base implements I {',
			'	#priv: T;',
			'	constructor(public override readonly x: T) { super(); this.#priv = x; }',
			'}'
		].join('\n'),
		parser: 'typescript',
		type: 'Program'
	},
	{
		name: 'ts_directive_prologue',
		source: '"use strict";\nlet a = 1;',
		parser: 'typescript',
		type: 'Program'
	},
	{
		// `with` is sloppy-mode Script code only, so this sample needs the source type.
		name: 'ts_with_statement',
		source: 'with (a) b;',
		parser: 'typescript',
		source_type: 'script',
		type: 'Program'
	},
	{
		// The two literal values the npm tree holds where the wire cannot: a regex literal's
		// `RegExp | null` (acorn's, `null` where the host refuses it) and a BigInt literal's
		// `bigint`, embedded as `npm_tree_literal` writes them.
		name: 'ts_regex_and_bigint_literals',
		source: 'const r = /a(b)/gu, b = 0x1_0n, n = -1n;',
		parser: 'typescript',
		type: 'Program'
	},
	{
		// `export default interface` — the TSInterfaceDeclaration member of the
		// ExportDefaultValue union.
		name: 'ts_export_default_interface',
		source: 'export default interface A {\n\ta: string;\n}',
		parser: 'typescript',
		type: 'Program'
	},
	{
		// Import attributes: bare `Identifier` key and quoted `Literal` key
		// (the `key: Identifier | Literal` union), on import + both re-export hosts.
		name: 'ts_import_attributes',
		source: [
			'import a from "./a" with { type: "json" };',
			'import b from "./b" with { "resolution-mode": "import" };',
			'export { c } from "./c" with { type: "json" };',
			'export * from "./d" with { type: "json" };'
		].join('\n'),
		parser: 'typescript',
		type: 'Program'
	},
	{
		// Over-rejection fixes: export-import-equals (`TSImportEqualsDeclaration`
		// with `isExport`), the UMD namespace export (`TSNamespaceExportDeclaration`),
		// and type-assertion assignment targets — the simple `=` left unwraps to the
		// inner target (`Identifier`), while `+=` keeps the assertion node.
		name: 'ts_assertion_targets_and_module_exports',
		source: [
			'export import NS = A.B;',
			'export as namespace Lib;',
			'(x as T) = 1;',
			'(y as U) += 2;',
			'[z as V] = arr;'
		].join('\n'),
		parser: 'typescript',
		type: 'Program'
	},
	{
		// String module specifiers (ES2022 `ModuleExportName : IdentifierName |
		// StringLiteral`): a string `imported`/`local`/`exported`, and the
		// `export * as 'str'` namespace name — the `ModuleExportName` union.
		name: 'ts_string_module_specifiers',
		source: [
			'import { "str a" as b } from "./a";',
			'export { c as "str c" } from "./c";',
			'export { "str d" as "str e" } from "./d";',
			'export * as "str f" from "./f";'
		].join('\n'),
		parser: 'typescript',
		type: 'Program'
	},
	{
		// Optional destructuring-pattern parameters (`[]?` / `{}?` / `[a]?: T`):
		// the `optional: true` flag on ArrayPattern/ObjectPattern, in a signature
		// member and the function-type path.
		name: 'ts_optional_pattern_params',
		source: [
			'interface I {',
			'\tm([]?): void;',
			'\tn({}?): void;',
			'\to([a]?: number[]): void;',
			'}',
			'type F = ([]?) => void;'
		].join('\n'),
		parser: 'typescript',
		type: 'Program'
	},
	{
		// Parameter decorators on non-identifier bindings — the `decorators` field
		// on ObjectPattern / ArrayPattern / AssignmentPattern (and, for a property,
		// the inner binding). acorn attaches a parameter's decorators to its
		// top-level binding node.
		name: 'ts_param_decorator_bindings',
		source: [
			'class A {',
			'\tconstructor(@d private a: number = 1) {}',
			'\tm(@d { a }: T, @e [b]: U, @f c = 1) {}',
			'}'
		].join('\n'),
		parser: 'typescript',
		type: 'Program'
	},
	{
		name: 'css_rule_at_media',
		source: '.foo { color: red; }\n@media (min-width: 600px) {\n\t.bar { padding: 1em 2em; }\n}',
		parser: 'css',
		type: 'StyleSheetFile'
	},
	{
		// The stylesheet-level `comments` array, POPULATED — the sibling above only
		// ever produces `[]`, which types the field's presence but no `CSSComment`.
		// Three readings in one sample: a structural comment (no `position`), one
		// lifted out of a declaration value, and one out of an at-rule prelude.
		name: 'css_comments',
		source:
			'/* top */\n.foo { color: /* v */ red; }\n@media /* p */ screen {\n\t.bar { top: 0; }\n}',
		parser: 'css',
		type: 'StyleSheetFile'
	},
	{
		name: 'svelte_script_element_style',
		source: [
			'<script lang="ts">',
			'\tlet x: number = 1;',
			'</script>',
			'',
			'<div class="a" on:click={() => x++}>{x}</div>',
			'',
			'<style>',
			'\t.a { color: red; }',
			'</style>'
		].join('\n'),
		parser: 'svelte',
		type: 'Root'
	},
	{
		name: 'svelte_blocks_and_directives',
		source: [
			'<script>',
			'\tlet items = [1, 2, 3];',
			'\tlet promise = fetch("/x");',
			'</script>',
			'',
			'{#each items as item, i (item)}',
			'\t<span use:enhance transition:fade>{i}: {item}</span>',
			'{/each}',
			'',
			'{#await promise}',
			'\tloading',
			'{:then value}',
			'\t{value}',
			'{:catch err}',
			'\t{err}',
			'{/await}'
		].join('\n'),
		parser: 'svelte',
		type: 'Root'
	}
];

/**
 * The `tsv` binary of the shared `--profile corpus` build world (docs/tasks.md §`build:check`),
 * which the `check:ast-types` task builds before running this.
 *
 * Exec'd directly rather than through `cargo run -p tsv_cli`: arm A fans out over every
 * curated sample at once, so that form was one cargo invocation PER SAMPLE, each re-resolving
 * the workspace and contending on the build lock to run a single parse. Inside `check` the
 * dev-profile binary it wanted was already built (by `cargo test --workspace`, a few legs
 * earlier), so the cost there was the spawns rather than a compile — but a STANDALONE
 * `npm run check:ast-types` had to build it, in a profile nothing else about this gate
 * needs. The wire is the writers' output, identical under either profile and feature set
 * (the diagnostic seams are inert and touch no `write_*` — verified by diffing the two
 * binaries' `parse` output).
 */
export const AST_TYPES_TSV_BIN = 'target/corpus/tsv';

/** The `tsc` project over the generated file. */
export const AST_TYPES_TSCONFIG = 'tsconfig.ast_types.json';

/**
 * A JSON wire's tree as TS source for the npm tree it decodes to, which the `.d.ts` types: the
 * same text but the two literal values JSON cannot hold, written as acorn's
 * (`benches/js/lib/js_values.ts`) — a regex literal's `value` as `new RegExp(…)` (or `null`,
 * where this host refuses the pattern), a BigInt literal's as `BigInt(…)` — so the arms type
 * what a consumer of `parse_<lang>` holds, not the wire's `{}` and digits.
 */
export function npm_tree_literal(wire: unknown): string {
	const values: string[] = [];
	const text = JSON.stringify(wire, function (this: unknown, key: string, value: unknown) {
		if (key !== 'value' || typeof this !== 'object' || this === null) return value;
		const acorn = acorn_literal_value(this);
		if (acorn === undefined) return value;
		const node = this as { regex?: { pattern: string; flags: string } };
		values.push(
			acorn.value === null
				? 'null'
				: typeof acorn.value === 'bigint'
					? `BigInt(${JSON.stringify(String(acorn.value))})`
					: `new RegExp(${JSON.stringify(node.regex!.pattern)}, ${JSON.stringify(node.regex!.flags)})`
		);
		return `\u0000js_value:${values.length - 1}`;
	});
	return text.replace(/"\\u0000js_value:(\d+)"/g, (_, n: string) => values[Number(n)]!);
}

async function parse(deps: CheckAstTypesDeps, sample: Sample): Promise<string> {
	const result = await deps.tsv.out(
		[
			'parse',
			'--content',
			sample.source,
			'--parser',
			sample.parser,
			...(sample.source_type ? ['--source-type', sample.source_type] : []),
			// the loc-bearing wire, so the `loc` / `name_loc` shapes stay typed: the
			// default wire is span-only, and arm C's fixtures pin it too
			'--locations'
		],
		{ cwd: deps.checkout }
	);
	if (result.kind !== 'exited' || result.code !== 0 || result.truncated) {
		throw new Error(`tsv parse failed for ${sample.name}:\n${result.stderr}`);
	}
	return npm_tree_literal(JSON.parse(result.stdout));
}

//
// The fixture corpus (arms B and C).
//

const FIXTURES_ROOT = 'tests/fixtures';

/**
 * Root interface per fixture input kind. A fixture whose input name is not here FAILS the
 * gate rather than being guessed at or warn-skipped — a warning inside a green gate is
 * invisible, and an unknown kind would otherwise exit arms B and C silently. A new input
 * kind is a deliberate one-line edit here.
 */
const ROOT_TYPE: Record<string, Sample['type']> = {
	'input.svelte': 'Root',
	'input.svelte.ts': 'Program',
	'input.ts': 'Program',
	'input.css': 'StyleSheetFile'
};

/**
 * A discriminant as the walk keys it: a node of the CSS tree (everything below a `StyleSheet` or
 * `StyleSheetFile` but a Svelte `StyleSheet`'s `attributes`) prefixed `css:`, as the table keys
 * its CSS entries — the CSS `Block` and the JS comment `Block` share a name and nothing else.
 */
const label_of = (type: string, css: boolean): string => (css ? `css:${type}` : type);

/** Whether `type` opens the CSS tree. */
const opens_css = (type: unknown): boolean => type === 'StyleSheet' || type === 'StyleSheetFile';

/**
 * The table's discriminants: DECLARED, every entry's `type` (CSS-keyed), and DATA, the
 * spellings a `data` field's `discriminators` name (`Boolean`, a DATA key inside Svelte's
 * evaluated `<svelte:options customElement>` props config, which the text of a wire cannot
 * tell from a discriminator) — names the `.d.ts` declares no node for.
 */
function table_discriminants(schema: AstSchema): { declared: Set<string>; data: Set<string> } {
	const declared = new Set<string>();
	const data = new Set<string>();
	for (const section of schema.sections) {
		for (const item of section.entries) {
			if (is_alias(item)) continue;
			if (item.type !== undefined) declared.add(label_of(item.type, item.css === true));
			for (const field of item.fields) for (const d of field.discriminators ?? []) data.add(d);
		}
	}
	return { declared, data };
}

/**
 * Floors, in the spirit of the audit gates' vacuity guards: a walk that resolves nothing, or
 * a corpus that quietly shrank, must fail rather than pass by absence. Both are minimums, so
 * ordinary fixture growth never touches them.
 */
const FIXTURES_MIN = 3500;
const DISCRIMINANTS_MIN = 180;
const SLOTS_MIN = 2400;

interface FixtureWire {
	path: string;
	root: Sample['type'];
	bytes: number;
	/** The `type` discriminants this wire contains, CSS-keyed (`label_of`; arm B). */
	types: Set<string>;
	/** The `ParentType.key->ChildType` slots this wire contains (arm C's cover target). */
	positions: Set<string>;
}

/**
 * The `ParentType.key -> ChildType` field SLOTS a wire tree contains — the unit arm C covers.
 *
 * ⚠️ **Granularity is the whole design of this gate, and it has been wrong twice.** Both
 * excess-property and value-type checking fire per (interface, key, value shape), so a cover
 * is only as strong as the unit it spans. Measured, in order:
 *
 * - A cover over node **TYPES** (99 files) missed a wrong `TSInterfaceDeclaration.extends` —
 *   the fixture supplying `TSExpressionWithTypeArguments` did so through a class `implements`
 *   clause, so the node was reached and the position was not.
 * - A cover over **POSITIONS** (`ParentType.key`, 267 files) caught that, and still missed
 *   three more: a loc-less `TSTypeAnnotation` on block bindings, two attachment hosts, and a
 *   `TSExpressionWithTypeArguments.expression` that is a `TSQualifiedName`. Each is a position
 *   already covered by some *other* value shape.
 * - Covering the **slot** — position plus the child's own discriminator — catches all of them.
 *
 * The cost is real and was measured before choosing: 267 files / ~1 s for positions vs 770
 * files / ~18 s for slots. Going back is a one-line change (drop the `->${child}` below), but
 * the trade it buys is exactly the class of bug this gate exists for.
 *
 * `#scalar` / `#empty` / `#obj` stand in where a value has no discriminator of its own, so a
 * scalar-vs-node change at a slot still registers as a distinct slot.
 *
 * Slots inside a `data` field's value (parent or child among `table_discriminants`' data names)
 * are skipped: the typed side is the data's own type there, not a node's, so covering them
 * spends `tsc` time grading nothing. Safe because every data name occurs only inside such a
 * value — the stale-name check is what keeps that true.
 *
 * The same walk collects the wire's discriminants (arm B), CSS-keyed like the slots.
 */
function wire_field_slots(
	json: unknown,
	data: ReadonlySet<string>
): { slots: Set<string>; types: Set<string> } {
	const out = new Set<string>();
	const types = new Set<string>();
	const shape = (v: unknown, css: boolean): string => {
		if (v === null || typeof v !== 'object') return '#scalar';
		// An array nested directly in an array also grades '#scalar' — no wire position holds
		// one today (checked over the corpus), so the conflation is unreachable, not a choice.
		if (Array.isArray(v)) return '#scalar';
		const t = (v as Record<string, unknown>).type;
		return typeof t === 'string' ? label_of(t, css || opens_css(t)) : '#obj';
	};
	const add = (parent: string, k: string, child: string): void => {
		if (data.has(parent) || data.has(child)) return;
		out.add(`${parent}.${k}->${child}`);
	};
	const visit = (n: unknown, css: boolean): void => {
		if (Array.isArray(n)) {
			for (const e of n) visit(e, css);
			return;
		}
		if (n === null || typeof n !== 'object') return;
		const obj = n as Record<string, unknown>;
		const inside = css || opens_css(obj.type);
		const parent = typeof obj.type === 'string' ? label_of(obj.type, inside) : null;
		if (parent !== null) types.add(parent);
		for (const [k, v] of Object.entries(obj)) {
			// A Svelte `<style>`'s attributes are template nodes, not CSS.
			const child_css = inside && !(obj.type === 'StyleSheet' && k === 'attributes');
			if (parent !== null && k !== 'type') {
				if (Array.isArray(v)) {
					if (v.length === 0) add(parent, k, '#empty');
					for (const e of v) add(parent, k, shape(e, child_css));
				} else {
					add(parent, k, shape(v, child_css));
				}
			}
			visit(v, child_css);
		}
	};
	visit(json, false);
	return { slots: out, types };
}

/** The fixture wires, or `null` after reporting an unknown input kind. */
async function collect_fixture_wires(
	checkout: FsReadDir,
	data: ReadonlySet<string>
): Promise<FixtureWire[] | null> {
	const out: FixtureWire[] = [];
	let unknown_kind = false;
	const walk = async (dir: string): Promise<void> => {
		const entries = [];
		for await (const e of checkout.list(dir)) entries.push(e);
		entries.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
		const names = new Set(entries.filter((e) => e.kind === 'file').map((e) => e.name));
		// `expected_ours.json` is tsv's wire where a fixture declares a parser divergence, and
		// the `.d.ts` describes what tsv emits — so it wins over the canonical `expected.json`.
		const pick = names.has('expected_ours.json')
			? 'expected_ours.json'
			: names.has('expected.json')
				? 'expected.json'
				: null;
		const input = [...names].find((n) => n.startsWith('input.') && !n.startsWith('input_invalid'));
		if (pick && input) {
			const root = ROOT_TYPE[input];
			if (!root) {
				console.error(
					`Unknown fixture input kind: ${dir}/${input} — add it to ROOT_TYPE so arms B and C` +
						` grade it; skipping would silently shrink the corpus.`
				);
				unknown_kind = true;
				return;
			} else {
				const path = `${dir}/${pick}`;
				const text = await checkout.read_text(path);
				// A no-oracle marker payload (`{"error": …}`) types nothing.
				if (!/^\s*\{\s*"error"/.test(text)) {
					// An oracle file is read in tsv's module dialect (`oracle_dialect.ts`): the
					// `.d.ts` types tsv's one import/export shape, not the oracles' two.
					const { slots, types } = wire_field_slots(
						normalize_oracle_dialect(JSON.parse(text)),
						data
					);
					out.push({ path, root, bytes: text.length, types, positions: slots });
				}
			}
		}
		for (const e of entries) {
			if (e.kind === 'directory') await walk(`${dir}/${e.name}`);
			if (unknown_kind) return;
		}
	};
	await walk(FIXTURES_ROOT);
	return unknown_kind ? null : out;
}

/**
 * Greedy minimal cover: repeatedly take the fixture carrying the most still-uncovered
 * discriminants PER BYTE, so the generated file stays small (weighting by count alone picks
 * the corpus's biggest files and inflates it ~7x). Ties break on path, so the selection is
 * deterministic and a failure reproduces.
 */
function cover(wires: FixtureWire[], wanted: Set<string>): FixtureWire[] {
	const uncovered = new Set(wanted);
	const chosen: FixtureWire[] = [];
	while (uncovered.size > 0) {
		let best: FixtureWire | null = null;
		let best_score = 0;
		let best_gain = 0;
		for (const w of wires) {
			let gain = 0;
			for (const t of w.positions) if (uncovered.has(t)) gain++;
			if (gain === 0) continue;
			const score = gain / Math.max(w.bytes, 1);
			if (
				score > best_score ||
				(score === best_score && gain > best_gain) ||
				(score === best_score && gain === best_gain && best !== null && w.path < best.path)
			) {
				best = w;
				best_score = score;
				best_gain = gain;
			}
		}
		if (!best) break;
		chosen.push(best);
		for (const t of best.positions) uncovered.delete(t);
	}
	chosen.sort((a, b) => (a.path < b.path ? -1 : 1));
	return chosen;
}

/**
 * The three arms (module doc).
 * @returns the exit code: `1` on drift or a refused corpus, else `0`
 */
export async function run_check_ast_types(deps: CheckAstTypesDeps): Promise<number> {
	const schema = parse_ast_schema(await deps.checkout.read_text(AST_SCHEMA_PATH));
	if ('errors' in schema) {
		console.error(`${AST_SCHEMA_PATH} does not read — run \`npm run check:ast-schema\`.`);
		return 1;
	}
	const { declared, data } = table_discriminants(schema);

	console.log(`Scanning ${FIXTURES_ROOT} …`);
	const wires = await collect_fixture_wires(deps.checkout, data);
	if (wires === null) return 1;
	const corpus_types = new Set<string>();
	for (const w of wires) for (const t of w.types) corpus_types.add(t);

	if (wires.length < FIXTURES_MIN) {
		console.error(
			`Only ${wires.length} fixture wire(s) resolved (floor ${FIXTURES_MIN}). The corpus walk is` +
				` broken or the tree moved — refusing to grade a shrunken corpus.`
		);
		return 1;
	}
	if (corpus_types.size < DISCRIMINANTS_MIN) {
		console.error(
			`Only ${corpus_types.size} wire discriminant(s) found (floor ${DISCRIMINANTS_MIN}).` +
				` The extraction is broken — refusing to grade.`
		);
		return 1;
	}

	// Arm B — every discriminant the wire produces is declared, or a data field's.
	const undeclared = [...corpus_types].filter((t) => !declared.has(t) && !data.has(t));
	undeclared.sort();
	const stale_data = [...data].filter((t) => !corpus_types.has(t));
	stale_data.sort();
	if (undeclared.length > 0 || stale_data.length > 0) {
		console.error('');
		if (undeclared.length > 0) {
			console.error(`Wire-type coverage gap — ${undeclared.length} discriminant(s) the fixture`);
			console.error(`corpus produces but ${AST_SCHEMA_PATH} has no entry for:`);
			for (const t of undeclared) console.error(`  ${t}`);
			console.error('');
			console.error('Add an entry for each one, then `npm run ast-schema:update`.');
		}
		if (stale_data.length > 0) {
			console.error(
				`Stale \`discriminators\` name(s) in the table — no longer produced by the corpus:`
			);
			for (const t of stale_data) console.error(`  ${t}`);
			console.error('Remove them; a data name that fires on nothing hides the next one.');
		}
		return 1;
	}
	console.log(
		`Wire-type coverage: ${corpus_types.size} discriminant(s) across ${wires.length} fixture` +
			` wire(s) — ${corpus_types.size - data.size} declared,` +
			` ${data.size} data.`
	);

	// Arm C — the minimal cover, typed against the .d.ts alongside the curated samples.
	const corpus_positions = new Set<string>();
	for (const w of wires) for (const t of w.positions) corpus_positions.add(t);
	if (corpus_positions.size < SLOTS_MIN) {
		console.error(
			`Only ${corpus_positions.size} wire field slot(s) found (floor ${SLOTS_MIN}).` +
				` The extraction is broken — refusing to grade.`
		);
		return 1;
	}
	const selected = cover(wires, corpus_positions);
	if (selected.length === 0) {
		console.error('Cover selection produced no fixtures — refusing to type-check nothing.');
		return 1;
	}
	console.log(
		`Cover: ${selected.length} fixture(s) span all ${corpus_positions.size} gradable wire field slot(s).`
	);

	const gen_name = '.drift_check.gen.ts';
	const gen_path = `scripts/${gen_name}`;

	const header = [
		'// Auto-generated by scripts/check_ast_types.ts — do not edit.',
		'// Tests that tsv_ast.d.ts accepts the shapes produced by `tsv parse` (curated samples)',
		'// and the shapes committed in the fixture corpus (computed cover).',
		"import type { Program, Root, StyleSheetFile } from '../crates/tsv_wasm/types/tsv_ast.d.ts';",
		''
	];

	console.log(`Parsing ${samples.length} curated sample(s)...`);
	const jsons = await Promise.all(samples.map((sample) => parse(deps, sample)));

	const body = samples.map((sample, i) => `const _${sample.name}: ${sample.type} = ${jsons[i]};\n`);

	for (const [i, w] of selected.entries()) {
		// Re-serialize compactly: the committed files are tab-indented, which is ~2x the bytes for
		// `tsc` to tokenize and buys nothing here.
		const compact = npm_tree_literal(
			normalize_oracle_dialect(JSON.parse(await deps.checkout.read_text(w.path)))
		);
		body.push(`// ${w.path}\nconst _cover_${i}: ${w.root} = ${compact};\n`);
	}

	await deps.scripts.write(gen_name, [...header, ...body].join('\n'));
	console.log(`Wrote ${gen_path}`);

	console.log(`Running \`tsc -p ${AST_TYPES_TSCONFIG}\` over ${gen_path}...`);
	const check = await deps.tsc.run(['-p', AST_TYPES_TSCONFIG], { cwd: deps.checkout });

	if (check.kind !== 'exited' || check.code !== 0) {
		console.error('');
		console.error(`Drift detected. ${gen_path} left in place for inspection.`);
		console.error(`Update ${AST_SCHEMA_PATH} to match the actual shape (then`);
		console.error(
			`\`npm run ast-schema:update\`), or fix the convert layer if the table is correct.`
		);
		return 1;
	}

	await deps.scripts.remove(gen_name);
	console.log(
		`OK — no drift across ${samples.length} curated sample(s) + ${selected.length} fixture cover file(s).`
	);
	return 0;
}
