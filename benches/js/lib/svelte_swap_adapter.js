/**
 * The Svelte parse swap's adapter: tsv's public Svelte AST turned into the internal AST
 * Svelte's compiler phases read, so `compile()` runs with tsv as its parser.
 *
 * One `parse_svelte(source, {locations: true})` call per component (the npm facade's, its
 * `{ok, ast, error}` result), then a single walk that adds Svelte's parse-time `metadata`,
 * keeps `loc` on JS nodes only, rebuilds the BigInt and regex literal values the wire cannot
 * carry, re-reads `<svelte:options>` through Svelte's own `read_options`, and re-raises the
 * validations and warnings Svelte's parser raises and tsv's does not.
 *
 * ⚠️ This file is never imported by path. `svelte_swap.ts` serves it as a module INSIDE the
 * Svelte compiler it patches (`<svelte>/src/compiler/phases/1-parse/__tsv_adapter.js`), so
 * every relative import below resolves to that one Svelte instance by construction — the
 * errors, warnings, state and node helpers the compiler itself uses. Its paths are therefore
 * Svelte's, not this directory's.
 *
 * It changes with the AST it adapts: a wire change that moves what Svelte's compiler reads
 * changes this file in the same commit, graded by `npm run compile:via-tsv`. Its known
 * non-goal is Svelte's error codes — every tsv parse failure is `js_parse_error`, with tsv's
 * message and position.
 *
 * The three parse-time checks stock Svelte keeps inline or unexported (the element-name
 * check, the duplicate-attribute check, the `<script>` attribute and context check) and its
 * `lang="ts"` sniff are copied below from Svelte `ADAPTER_SVELTE_VERSION`
 * (`svelte_swap.ts`), still raising through Svelte's own `e` / `w`; a Svelte pin bump fails
 * the swap's install until they are re-read against the new release.
 *
 * @module
 */

/** @import { AST } from '#compiler' */
import * as e from '../../errors.js';
import * as w from '../../warnings.js';
import { is_void, REGEX_VALID_TAG_NAME } from '../../../utils.js';
import { disallow_children, ExpressionMetadata } from '../nodes.js';
import { locator } from '../../state.js';
import { is_text_attribute } from '../../utils/ast.js';
import read_options from './read/options.js';
import { regex_valid_component_name } from './state/element.js';

/**
 * The facade's `parse_svelte` — the npm packages' published call, over whichever engine the
 * caller loaded (`svelte_swap.ts` `SvelteSwapParse`).
 * @typedef {(source: string, options: { locations: true }) =>
 *   { ok: true, ast: unknown } | { ok: false, error: { message: string, start: number } }} ParseSvelte
 */

//
// Copied from Svelte (`ADAPTER_SVELTE_VERSION`), each from the file named
//

// `phases/1-parse/index.js`, the `Parser` constructor's `lang="ts"` sniff
const regex_lang_attribute =
	/<!--[^]*?-->|<script\s+(?:[^>]*|(?:[^=>'"/]+=(?:"[^"]*"|'[^']*'|[^>\s]+)\s+)*)lang=(["'])?([^"' >]+)\1[^>]*>/g;

/**
 * Whether the component's `<script>` is `lang="ts"`, as Svelte's `Parser` decides it.
 * @param {string} template
 */
function is_typescript(template) {
	let match_lang;

	do match_lang = regex_lang_attribute.exec(template);
	while (match_lang && match_lang[0][1] !== 's'); // ensure it starts with '<s' to match script tags

	regex_lang_attribute.lastIndex = 0;

	return match_lang?.[2] === 'ts';
}

// `phases/1-parse/state/element.js`, module-private there
const regex_doctype_name = /^![a-zA-Z]+$/;
const regex_namespaced_name = /^[a-zA-Z][a-zA-Z0-9]*:[a-zA-Z][a-zA-Z0-9-]*[a-zA-Z0-9]$/;

/** @param {string} name */
function is_valid_element_name(name) {
	// DOCTYPE (e.g. !DOCTYPE)
	if (regex_doctype_name.test(name)) return true;
	// svelte:* meta tags (e.g. svelte:element, svelte:head)
	if (regex_namespaced_name.test(name)) return true;
	// standard HTML/SVG/MathML elements and custom elements
	return REGEX_VALID_TAG_NAME.test(name);
}

/**
 * `phases/1-parse/state/element.js`, inline in `element()`'s attribute loop.
 * @param {string[]} unique_names
 * @param {any} attribute
 */
function check_unique_attribute(unique_names, attribute) {
	// animate and transition can only be specified once per element so no need
	// to check here, use can be used multiple times, same for the on directive
	// finally let already has error handling in case of duplicate variable names
	if (
		attribute.type === 'Attribute' ||
		attribute.type === 'BindDirective' ||
		attribute.type === 'StyleDirective' ||
		attribute.type === 'ClassDirective'
	) {
		// `bind:attribute` and `attribute` are just the same but `class:attribute`,
		// `style:attribute` and `attribute` are different and should be allowed together
		// so we concatenate the type while normalizing the type for BindDirective
		const type = attribute.type === 'BindDirective' ? 'Attribute' : attribute.type;
		if (unique_names.includes(type + attribute.name)) {
			e.attribute_duplicate(attribute);
			// <svelte:element bind:this this=..> is allowed
		} else if (attribute.name !== 'this') {
			unique_names.push(type + attribute.name);
		}
	}
}

// `phases/1-parse/read/script.js`, inline in `read_script`
const RESERVED_ATTRIBUTES = ['server', 'client', 'worker', 'test', 'default'];
const ALLOWED_ATTRIBUTES = ['context', 'generics', 'lang', 'module'];

/**
 * Validate a top-level `<script>`'s attributes, raising what `read_script` raises.
 * @param {any[]} attributes
 */
function check_script_attributes(attributes) {
	for (const attribute of attributes) {
		if (RESERVED_ATTRIBUTES.includes(attribute.name)) {
			e.script_reserved_attribute(attribute, attribute.name);
		}

		if (!ALLOWED_ATTRIBUTES.includes(attribute.name)) {
			w.script_unknown_attribute(attribute);
		}

		if (attribute.name === 'module') {
			if (attribute.value !== true) {
				// Deliberately a generic code to future-proof for potential other attributes
				e.script_invalid_attribute_value(attribute, attribute.name);
			}
		}

		if (attribute.name === 'context') {
			if (attribute.value === true || !is_text_attribute(attribute)) {
				e.script_invalid_context(attribute);
			}

			const value = attribute.value[0].data;

			if (value !== 'module') {
				e.script_invalid_context(attribute);
			}
		}
	}
}

//
// The adapter
//

const regex_closing_tag_end = /<\/[^<>]*>$/;

/** Element-like nodes: their fragment is transparent, and their names must be valid. */
const ELEMENT_TYPES = new Set([
	'RegularElement',
	'Component',
	'TitleElement',
	'SlotElement',
	'SvelteBody',
	'SvelteBoundary',
	'SvelteComponent',
	'SvelteDocument',
	'SvelteElement',
	'SvelteFragment',
	'SvelteHead',
	'SvelteOptions',
	'SvelteSelf',
	'SvelteWindow'
]);

/** Nodes whose parse-time `metadata` is a lone `ExpressionMetadata`. */
const EXPRESSION_METADATA_TYPES = new Set([
	'Component',
	'SvelteComponent',
	'SvelteElement',
	'ExpressionTag',
	'HtmlTag',
	'ConstTag',
	'DeclarationTag',
	'AttachTag',
	'SpreadAttribute',
	'IfBlock',
	'AwaitBlock',
	'KeyBlock',
	'AnimateDirective',
	'BindDirective',
	'ClassDirective',
	'LetDirective',
	'OnDirective',
	'StyleDirective',
	'TransitionDirective',
	'UseDirective'
]);

/** Template and CSS nodes, which carry no `loc` in Svelte's AST (JS nodes do). */
const SVELTE_TYPES = new Set([
	...ELEMENT_TYPES,
	...EXPRESSION_METADATA_TYPES,
	'Root',
	'Fragment',
	'Text',
	'Comment',
	'DebugTag',
	'RenderTag',
	'Attribute',
	'EachBlock',
	'SnippetBlock',
	'Script',
	'StyleSheet',
	'Rule',
	'Atrule',
	'Block',
	'Declaration',
	'SelectorList',
	'ComplexSelector',
	'RelativeSelector',
	'Combinator',
	'TypeSelector',
	'IdSelector',
	'ClassSelector',
	'AttributeSelector',
	'PseudoElementSelector',
	'PseudoClassSelector',
	'NestingSelector',
	'Percentage',
	'Nth',
	'CSSComment'
]);

/**
 * @typedef {{
 *   template: string;
 *   warnings: Array<{ at: number, raise: () => void }>;
 * }} Context
 * `warnings` holds the parse-time warnings (and the checks that raise them), each with
 * the offset at which Svelte's reader would raise it, so they're emitted in Svelte's order
 */

/**
 * Parse a component with tsv into Svelte's internal AST — the swapped `parse` phase.
 * @param {string} template
 * @param {ParseSvelte} parse_svelte
 * @returns {AST.Root}
 */
export function parse_tsv(template, parse_svelte) {
	const ts = is_typescript(template);
	const parsed = parse_svelte(template, { locations: true });
	// a source that doesn't parse comes back as `{ok: false, error}`, its `message` one line
	if (!parsed.ok) e.js_parse_error(parsed.error.start, parsed.error.message);
	/** @type {any} */
	const root = parsed.ast;

	root.metadata = { ts };

	/** @type {Context} */
	const context = { template, warnings: [] };

	hydrate(root.fragment, context);
	if (root.css) {
		hydrate(root.css, context);
		check_attributes(root.css.attributes);
	}
	if (root.instance) hydrate_script(root.instance, context);
	if (root.module) hydrate_script(root.module, context);

	context.warnings.sort((a, b) => a.at - b.at);
	for (const { raise } of context.warnings) raise();

	if (root.options) {
		hydrate(root.options.attributes, context);
		const { start, end } = root.options;
		const name = 'svelte:options';
		/** @type {AST.SvelteOptionsRaw} */
		const raw = {
			type: 'SvelteOptions',
			start,
			end,
			name,
			name_loc: { start: locator(start + 1), end: locator(start + 1 + name.length) },
			attributes: root.options.attributes,
			fragment: { type: 'Fragment', nodes: [], metadata: { transparent: true, dynamic: false } }
		};
		root.options = read_options(raw);
		disallow_children(raw);
		Object.defineProperty(root.options, '__raw__', { value: raw, enumerable: false });
	}

	delete root.loc;
	return root;
}

/**
 * @param {any} script
 * @param {Context} context
 */
function hydrate_script(script, context) {
	// like Svelte, the `Program` spans the whole `<script>` element, for sourcemaps
	script.content.loc = script.loc;
	delete script.loc;
	for (const attribute of script.attributes) hydrate(attribute, context);
	check_attributes(script.attributes);
	context.warnings.push({
		at: script.end,
		raise: () => check_script_attributes(script.attributes)
	});
	hydrate_js(script.content);
}

/** @param {any[]} attributes */
function check_attributes(attributes) {
	/** @type {string[]} */
	const unique_names = [];
	for (const attribute of attributes) check_unique_attribute(unique_names, attribute);
}

/**
 * Walks template and CSS nodes, handing JS subtrees to `hydrate_js`.
 * @param {any} node
 * @param {Context} context
 */
function hydrate(node, context) {
	if (node === null || typeof node !== 'object') return;

	if (Array.isArray(node)) {
		for (const child of node) hydrate(child, context);
		return;
	}

	const type = node.type;

	if (type !== undefined && !SVELTE_TYPES.has(type)) {
		hydrate_js(node);
		return;
	}

	delete node.loc;

	if (EXPRESSION_METADATA_TYPES.has(type)) {
		node.metadata = { expression: new ExpressionMetadata() };
	}

	switch (type) {
		case 'Fragment':
			node.metadata = { transparent: false, dynamic: false };
			check_implicitly_closed(node.nodes, context);
			break;

		case 'RegularElement':
			node.metadata = {
				svg: false,
				mathml: false,
				scoped: false,
				has_spread: false,
				path: [],
				synthetic_value_node: null
			};
			break;

		case 'Attribute':
			node.metadata = { delegated: false, needs_clsx: false };
			break;

		case 'EachBlock':
			node.metadata = null;
			break;

		case 'SnippetBlock':
			node.metadata = { can_hoist: false, sites: new Set() };
			break;

		case 'RenderTag':
			node.metadata = {
				expression: new ExpressionMetadata(),
				dynamic: false,
				arguments: [],
				path: [],
				snippets: new Set()
			};
			break;

		case 'Rule':
			node.metadata = {
				parent_rule: null,
				has_local_selectors: false,
				has_global_selectors: false,
				is_global_block: false
			};
			break;

		case 'ComplexSelector':
			node.metadata = { rule: null, is_global: false, used: false };
			break;

		case 'RelativeSelector':
			node.metadata = { is_global: false, is_global_like: false, scoped: false };
			break;
	}

	if (ELEMENT_TYPES.has(type)) {
		if (!EXPRESSION_METADATA_TYPES.has(type) && type !== 'RegularElement') node.metadata = {};
		check_element(node, context);
	}

	for (const key in node) {
		if (key === 'metadata' || key === 'loc' || key === 'name_loc') continue;
		const value = node[key];
		if (value !== null && typeof value === 'object') hydrate(value, context);
	}

	if (ELEMENT_TYPES.has(type) && !node.fragment.nodes.some(is_declaration_tag)) {
		node.fragment.metadata.transparent = true;
	}
}

/** @param {any} node */
function is_declaration_tag(node) {
	return node.type === 'DeclarationTag';
}

/**
 * JS subtrees keep their `loc`; BigInt and regex literals need their values rebuilt, since
 * tsv's wire can't carry them.
 * @param {any} node
 */
function hydrate_js(node) {
	if (node === null || typeof node !== 'object') return;

	if (Array.isArray(node)) {
		for (const child of node) hydrate_js(child);
		return;
	}

	if (node.type === 'Literal') {
		if (node.bigint !== undefined) {
			node.value = BigInt(node.bigint);
		} else if (node.regex !== undefined) {
			node.value = create_regex(node.regex);
		}
	}

	for (const key in node) {
		if (key === 'loc') continue;
		const value = node[key];
		if (key === 'leadingComments' || key === 'trailingComments') {
			// attached comments carry no `loc` (`root.comments`' entries do)
			for (const comment of value) delete comment.loc;
		} else if (value !== null && typeof value === 'object') {
			hydrate_js(value);
		}
	}
}

/**
 * Like acorn, `null` when the runtime can't build the regex
 * @param {{ pattern: string, flags: string }} regex
 */
function create_regex(regex) {
	try {
		return new RegExp(regex.pattern, regex.flags);
	} catch {
		return null;
	}
}

/**
 * The checks Svelte's element reader makes that tsv doesn't.
 * @param {any} node
 * @param {Context} context
 */
function check_element(node, context) {
	const { template, warnings } = context;
	const name = node.name;

	if (!is_valid_element_name(name) && !regex_valid_component_name.test(name)) {
		e.tag_invalid_name({ start: node.start + 1, end: node.start + 1 + name.length });
	}

	check_attributes(node.attributes);

	if (node.type === 'SvelteElement' && node.tag) {
		// a non-expression `this` (`this="div"`) is read from its text, with a warning
		const start = template.lastIndexOf('this', node.tag.start - 1);
		let i = start + 4;
		while (/[\s=]/.test(template[i])) i++;
		const quote = template[i];
		if (quote === '"' || quote === "'") {
			const end = template.indexOf(quote, i + 1) + 1;
			const value = template.slice(i + 1, end - 1);
			// `this="{tag}"` is still an expression attribute
			if (!(value.startsWith('{') && value.endsWith('}'))) {
				warnings.push({ at: end, raise: () => w.svelte_element_invalid_this({ start, end }) });
			}
		} else if (quote !== '{') {
			const end = node.tag.end;
			warnings.push({ at: end, raise: () => w.svelte_element_invalid_this({ start, end }) });
		}
	}
}

/**
 * Svelte warns when a regular element's closing tag is omitted (`<li>a<li>b`); tsv parses
 * the same tree silently, so the omission is recovered from the source.
 * @param {any[]} nodes
 * @param {Context} context
 */
function check_implicitly_closed(nodes, context) {
	const { template, warnings } = context;
	for (let i = 0; i < nodes.length; i++) {
		const node = nodes[i];
		if (node.type !== 'RegularElement' || is_void(node.name)) continue;

		const end = node.end;
		if (template.startsWith('/>', end - 2)) continue;
		if (regex_closing_tag_end.test(template.slice(node.start, end))) {
			const closing = template.slice(template.lastIndexOf('</', end - 1) + 2, end - 1).trimEnd();
			if (closing === node.name) continue;
		}

		const fragment_start = node.fragment.nodes[0]?.start ?? end;

		if (template[end + 1] === '/') {
			// closed by an ancestor's closing tag
			const closing = /^<\/([^\s>]*)/.exec(template.slice(end))?.[1];
			if (closing === undefined || closing === node.name) continue;
			warnings.push({
				at: end,
				raise: () =>
					w.element_implicitly_closed(
						{ start: node.start, end: fragment_start },
						`</${closing}>`,
						`</${node.name}>`
					)
			});
		} else if (template[end] === '<') {
			// closed by the next sibling's opening tag
			const next = /^<([^\s/>]+)/.exec(template.slice(end))?.[1];
			if (next === undefined) continue;
			warnings.push({
				at: end,
				raise: () =>
					w.element_implicitly_closed(
						{ start: node.start, end: fragment_start },
						`<${next}>`,
						`</${node.name}>`
					)
			});
		}
	}
}
