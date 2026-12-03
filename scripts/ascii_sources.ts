/**
 * The ASCII rule for the JavaScript tsv's npm packages ship: every `.js` / `.cjs` / `.mjs` a
 * package loads is ASCII, comments included. V8 keeps a script's source one byte per character
 * only when every character fits in Latin-1; one above U+00FF (an em dash, an ellipsis) makes the
 * whole source two bytes per character, doubling what it holds and slowing the scanner on every
 * cold load. ASCII is the stricter, simpler statement of that line. A character a string, template
 * or regular expression literal needs is spelled with its `\u` escape, so the runtime value is
 * unchanged.
 *
 * Three readers: `scripts/ascii_sources_test.ts` (in `test:node`, so `check`) holds the
 * hand-written and generated npm sources and the Rust doc comments wasm-bindgen copies into the
 * glue, with no build; `scripts/patch_npm_package_test.ts` holds the patcher's generated entries
 * over a synthetic glue; `scripts/validate_artifacts.ts` holds every staged package's shipped
 * scripts, the real glue and the patcher's generated entries included.
 *
 * @module
 */

/** One character outside ASCII, by its 1-based line and 1-based column in code points. */
export interface NonAsciiSite {
	line: number;
	column: number;
	code_point: number;
}

/** Whether a package file is a script a runtime loads, so the rule holds it. */
export const is_shipped_script = (path: string): boolean => /\.[cm]?js$/.test(path);

/** Every character of `text` outside ASCII, in order. */
export const non_ascii_sites = (text: string): Array<NonAsciiSite> => {
	const sites: Array<NonAsciiSite> = [];
	let line = 1;
	let column = 0;
	for (const char of text) {
		const code_point = char.codePointAt(0)!;
		if (code_point === 0x0a) {
			line++;
			column = 0;
			continue;
		}
		column++;
		if (code_point > 0x7f) sites.push({ line, column, code_point });
	}
	return sites;
};

/** A site as a failure line names it: `path:line:column: U+XXXX 'c' is not ASCII`. */
export const format_non_ascii_site = (path: string, site: NonAsciiSite): string => {
	const hex = site.code_point.toString(16).toUpperCase().padStart(4, '0');
	const escape = site.code_point > 0xffff ? `\\u{${hex}}` : `\\u${hex}`;
	return (
		`${path}:${site.line}:${site.column}: U+${hex} '${String.fromCodePoint(site.code_point)}' ` +
		`is not ASCII (respell a comment in ASCII; in a literal, escape it: ${escape})`
	);
};
