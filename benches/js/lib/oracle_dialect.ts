/**
 * The compare-time normalizer: the canonical parsers' two module dialects read as the one full
 * ESTree shape tsv's wire emits — the TypeScript twin of `tsv_debug`'s `oracle_dialect`
 * (crates/tsv_debug/src/oracle_dialect.rs), with the same rule list.
 *
 * tsv writes every import/export node one way in every document: `ImportExpression.options`
 * (`Expression | null`), `attributes` (`[]` with no `with` clause), `importKind` / `exportKind`
 * (`"value"` included) and `phase` (`null` when the import has none). acorn-typescript spells
 * the second argument of `import()` as a skip-if-empty `arguments` array and omits
 * `attributes` with no `with` clause and `phase` without one; vanilla acorn (a Svelte
 * component without `lang="ts"`) omits a `"value"` kind and `phase`. Every gate that compares
 * tsv's wire with an oracle's reads the oracle through `normalize_oracle_dialect` first — a
 * normalization class, never a documented divergence
 * (docs/conformance_svelte.md §Module dialect).
 *
 * The rules:
 * - `ImportExpression`: `arguments: [x]` becomes `options: x` in its place; with neither key,
 *   `options: null`.
 * - `ImportDeclaration`, `ImportExpression`: no `phase` → `phase: null`.
 * - `ImportDeclaration`, `ExportNamedDeclaration`, `ExportAllDeclaration`: no `attributes` →
 *   `attributes: []`.
 * - `ImportDeclaration`, `ImportSpecifier`: no `importKind` → `importKind: "value"`.
 * - `ExportNamedDeclaration`, `ExportDefaultDeclaration`, `ExportAllDeclaration`,
 *   `ExportSpecifier`: no `exportKind` → `exportKind: "value"`.
 *
 * @module
 */

/** Which rules each node type takes. */
interface DialectRules {
	options?: true;
	phase?: true;
	attributes?: true;
	import_kind?: true;
	export_kind?: true;
}

const RULES: Readonly<Record<string, DialectRules>> = {
	ImportExpression: { options: true, phase: true },
	ImportDeclaration: { phase: true, attributes: true, import_kind: true },
	ImportSpecifier: { import_kind: true },
	ExportNamedDeclaration: { attributes: true, export_kind: true },
	ExportAllDeclaration: { attributes: true, export_kind: true },
	ExportDefaultDeclaration: { export_kind: true },
	ExportSpecifier: { export_kind: true }
};

/**
 * Normalize every node of `tree` to the full ESTree module shape, in place, and return it.
 * Iterative: an oracle tree is as deep as the source that produced it.
 *
 * @mutates tree - every import/export node gains the keys its dialect omits, and an
 * `ImportExpression`'s `arguments` is replaced by `options` at its position
 */
export function normalize_oracle_dialect<T>(tree: T): T {
	const stack: unknown[] = [tree];
	while (stack.length > 0) {
		const node = stack.pop();
		if (node === null || typeof node !== 'object') continue;
		if (Array.isArray(node)) {
			for (const item of node) stack.push(item);
			continue;
		}
		const object = node as Record<string, unknown>;
		const rules = typeof object.type === 'string' ? RULES[object.type] : undefined;
		if (rules !== undefined) normalize_node(object, rules);
		for (const value of Object.values(object)) stack.push(value);
	}
	return tree;
}

/** The attached-comment lists, which Svelte appends after every other key. */
const COMMENT_KEYS = new Set(['leadingComments', 'trailingComments']);

/**
 * One object's rules. An added key goes ahead of the attached-comment lists, else last, and
 * `options` takes `arguments`' place — the Rust twin's order, the oracle's child-bearing order
 * kept.
 */
function normalize_node(object: Record<string, unknown>, rules: DialectRules): void {
	const added: Array<[string, unknown]> = [];
	let options: [unknown] | null = null;
	if (rules.options && !('options' in object)) {
		const args = object.arguments;
		if ('arguments' in object) options = [Array.isArray(args) && args.length > 0 ? args[0] : null];
		else added.push(['options', null]);
	}
	if (rules.phase && !('phase' in object)) added.push(['phase', null]);
	if (rules.attributes && !('attributes' in object)) added.push(['attributes', []]);
	if (rules.import_kind && !('importKind' in object)) added.push(['importKind', 'value']);
	if (rules.export_kind && !('exportKind' in object)) added.push(['exportKind', 'value']);
	if (added.length === 0 && options === null) return;
	// rebuild in order: `options` in `arguments`' place, the added keys ahead of the comments
	const entries = Object.entries(object);
	for (const [key] of entries) delete object[key];
	let placed = false;
	for (const [key, value] of entries) {
		if (!placed && COMMENT_KEYS.has(key)) {
			for (const [k, v] of added) object[k] = v;
			placed = true;
		}
		if (key === 'arguments' && options !== null) object.options = options[0];
		else object[key] = value;
	}
	if (!placed) for (const [k, v] of added) object[k] = v;
}
