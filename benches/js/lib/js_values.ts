/**
 * The two literal values the npm tree holds where the JSON wire cannot, stated as acorn builds
 * them — the ONE exception every gate that holds a decoded tree to a JSON wire makes.
 *
 * tsv's JSON wire (the native CLI, the C FFI, the Rust crates, the fixtures' `expected*.json`)
 * spells a regex literal's `value` as `{}` and a BigInt literal's as its decimal digits — what
 * `JSON.stringify` makes of acorn's own tree, since JSON has no `RegExp` or `bigint`. The npm
 * packages' `parse_<lang>` decodes the tape into acorn's in-memory values instead: a `RegExp` of
 * `regex.pattern` / `regex.flags` (`null` where the host refuses them) and a `bigint`
 * (`crates/tsv_wasm/types/tsv_ast_schema.json`'s `js_value` fields). That is a representability
 * rule, not a divergence; every other value of the two trees is the same.
 *
 * So a comparison of a decoded tree against a JSON wire grades `value` on exactly those two
 * literals against acorn's rule, re-derived here from the wire node's OTHER fields — the regex
 * from `regex`, the BigInt from `raw` (acorn's `stringToBigInt` input), not from the `bigint`
 * field the decoder reads — and compares everything else exactly.
 *
 * Node-modules-free: `scripts/` imports it.
 *
 * @module
 */

/**
 * acorn's regex literal `value` (`pp.readRegexp`): a `RegExp`, or `null` when this host cannot
 * construct one.
 */
export function acorn_regexp_value(pattern: string, flags: string): RegExp | null {
	try {
		return new RegExp(pattern, flags);
	} catch {
		return null;
	}
}

/**
 * acorn's BigInt literal `value` (`stringToBigInt`): the literal's text, numeric separators
 * dropped, read by `BigInt` — `raw` less its `n`.
 */
export const acorn_bigint_value = (raw: string): bigint =>
	BigInt(raw.slice(0, -1).replace(/_/g, ''));

/**
 * The value acorn holds in place of `wire_node.value`, when `wire_node` is a literal whose
 * JSON-wire `value` stands for one JSON cannot hold — a `Literal` carrying a `regex` object or a
 * `bigint` string — else `undefined`.
 */
export function acorn_literal_value(
	wire_node: object
): { value: RegExp | bigint | null } | undefined {
	const node = wire_node as Record<string, unknown>;
	if (node.type !== 'Literal') return undefined;
	const regex = node.regex as Record<string, unknown> | undefined;
	if (
		typeof regex === 'object' &&
		regex !== null &&
		typeof regex.pattern === 'string' &&
		typeof regex.flags === 'string'
	) {
		return { value: acorn_regexp_value(regex.pattern, regex.flags) };
	}
	if (typeof node.bigint === 'string' && typeof node.raw === 'string') {
		return { value: acorn_bigint_value(node.raw) };
	}
	return undefined;
}

/** Whether `v` is a `RegExp`, read by its brand rather than `instanceof` (any realm's). */
const is_regexp = (v: unknown): v is RegExp =>
	Object.prototype.toString.call(v) === '[object RegExp]';

const describe = (v: unknown): string =>
	typeof v === 'bigint'
		? `${v}n`
		: is_regexp(v)
			? `RegExp ${String(v)}`
			: typeof v === 'string'
				? JSON.stringify(v)
				: v === null
					? 'null'
					: typeof v;

/**
 * Where a decoded tree's `value` departs from acorn's on the literal `wire_node` names, as
 * `decoded vs acorn's`, or `null` when they agree: the same `bigint`, or a `RegExp` with acorn's
 * `source` and `flags`, or `null` where acorn's is.
 */
export function js_value_difference(value: unknown, wire_node: object): string | null {
	const want = acorn_literal_value(wire_node);
	if (want === undefined) return `${describe(value)} where the wire holds no regex or BigInt`;
	const expected = want.value;
	const same =
		expected === null
			? value === null
			: typeof expected === 'bigint'
				? value === expected
				: is_regexp(value) && value.source === expected.source && value.flags === expected.flags;
	return same ? null : `${describe(value)} vs acorn's ${describe(expected)}`;
}

/**
 * `JSON.stringify`'s replacer that spells a `bigint` and a `RegExp` as their literals (`10n`,
 * `/a/g`), so two trees that hold acorn's values — two engines', two runtimes', a located tree
 * and its default — compare by text, those values included, where a bare `JSON.stringify` throws
 * on the one and writes `{}` for the other. Never the JSON wire's spelling
 * (`json_wire_replacer`): a `"10n"` string and a `10n` bigint spell alike, which only matters
 * between two trees that are both npm trees.
 */
export function literal_values_replacer(_key: string, value: unknown): unknown {
	return typeof value === 'bigint' ? `${value}n` : is_regexp(value) ? String(value) : value;
}

/**
 * `JSON.stringify`'s replacer that spells an npm-parsed tree as the JSON wire of the same parse:
 * the two literal values JSON cannot hold back to the wire's spelling — a BigInt literal's
 * `bigint` as its decimal digits, a regex literal's `RegExp` (or `null`, where the host refused
 * it) as `{}` — and every other value as itself. The shipped `npm/cli.js` states the same rule
 * for its `tsv parse` output (`wire_value`), held to the native CLI by the package suites.
 */
export function json_wire_replacer(this: unknown, key: string, value: unknown): unknown {
	if (key !== 'value' || typeof this !== 'object' || this === null) return value;
	const holder = this as Record<string, unknown>;
	if (holder.type !== 'Literal') return value;
	if (typeof value === 'bigint') return String(value);
	return holder.regex !== undefined ? {} : value;
}
