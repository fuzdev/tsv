# Svelte Conformance

The tsv parser aims for **exact AST compatibility** with Svelte's parser on every field but `loc` and `name_loc` — the same keys, values and key presence on every node of the span-only wire every binding emits, in a key order that is tsv's own (§Key Order); `loc` (opt-in) follows one definition and reproduces none of Svelte's `loc` quirks (§Svelte Template Corrections). This document catalogs tsv's compatibility behaviors and intentional corrections; the TypeScript parser's corrections are their own catalog, [conformance_svelte_ts.md](./conformance_svelte_ts.md).

## Mental Model

**Matched**: tsv produces the same AST as Svelte, key order aside (the goal). This includes replicating Svelte's quirky behaviors for tool compatibility.

**Unmatched**: tsv produces different AST. The suffix `_svelte_divergence` marks these fixtures. tsv differs when Svelte or acorn-typescript is wrong — a spec violation, a missing feature, or a bug tsv corrects (e.g. Svelte's comment glue duplicating a comment across `<script>` boundaries). One exception isn't a correction: a lone UTF-16 surrogate can't survive tsv's UTF-8 strings (→ U+FFFD), so tsv differs there despite acorn being right. A difference in key order alone is never one (§Key Order).

**Errors**: where both parsers reject, the conformance gates (an `input_invalid_*` fixture, `conformance:svelte-fixtures`' verdict parity) grade only that both reject, never an error's wording; a few positions are pinned against Svelte's in `tests/*.rs`. A tsv error is a message with no error code and a single position (a point, never a span), which for most errors is Svelte's position too. Where the two part, it is usually by one of three conventions. A `{:…}` continuation or `{/…}` close that does not fit its block points at its `{` in tsv, where Svelte points just past it (at the `:` or `/`, at a mismatched close's block name, or further in). A closing element tag `</x>` with no open element of its name to close points at its `/` in tsv and at its `<` in Svelte. A construct the input never closes — a comment, a `<script>`, `<style>` or `<textarea>`, a `{@…}` tag, a quoted attribute value — points where it opens in tsv (its `<`, the tag's keyword, the quote), where Svelte points where it gave up, usually the end of the input; a block keyword missing the whitespace after it (`{#key}`, `{@html}`) reads the same way, tsv at the keyword and Svelte at the byte the whitespace was due. tsv has no error-tolerant mode (Svelte's `loose` parse, which editor tooling uses), and its parse raises none of the checks and warnings Svelte's reader makes beside the tree — a duplicate attribute, a reserved or unknown `<script>` attribute, an implicitly closed element, a non-expression `<svelte:element this>`. A consumer that needs them raises them from the tree, as the parse-swap check's adapter does ([compile_tooling.md §Parse-Swap Check](./compile_tooling.md#parse-swap-check-compilevia-tsv)).

## Classification

- **Compat behavior** — Svelte has quirky but harmless behavior (design choices, tokenization quirks, output that doesn't affect semantics). tsv replicates it in AST output
- **Correction** — Svelte/acorn violates spec, corrupts semantics, or lacks a spec-defined feature (e.g. acorn omitting an anonymous class expression's `id` for implements-first heritage). tsv produces correct/complete AST
- **Representation limit** — a value acorn keeps can't round-trip tsv's UTF-8 strings (lone surrogate → U+FFFD; `raw` unaffected). Rare, not a correction
- **Resource limit** — an input nested or chained past tsv's depth limits is refused, where the canonical parser accepts it up to its own stack (§Depth Limits). A sanctioned over-rejection, not a correction

**Critical distinction**: Compat behaviors apply ONLY to **AST/JSON output** for tool compatibility. The tsv **formatter** always produces clean, standards-compliant code.

## Key Order

**The wire's key order is tsv's own: one order per node type.** What matches the canonical parser is every key, its value and whether it is present — not the sequence the keys come in. The canonical parsers' order is a by-product of how each builds a node, and it varies within one type: acorn-typescript writes a class member's modifier keys, and a `TSTypeParameter`'s `const` / `in` / `out`, in the order the source spells them, and places `declare` by parse route. A consumer that reads JSON by key never sees the difference; one that meets a type's keys in one sequence — a decoder generated per type — needs a single order to rely on. Each type keeps its base canonical order, its route-dependent variants collapsed into it.

The order is free only where nothing walks it:

- **Scalar keys**, and every key of a `type`-less object, in any order.
- **Child-bearing keys** — a key holding a positioned node or an array of them, `leadingComments` / `trailingComments` included — keep acorn's and Svelte's relative order. Svelte's `add_comments` and its compiler's visitors walk a node's children in key order, so moving one would move what they see.
- **TypeScript-only children** (`typeAnnotation`, `typeParameters`, `returnType`, …) are free as far as Svelte's compiler goes: its `remove_typescript_nodes` deletes them before any visitor runs. Comment attachment walks them first, though, and that is the one place key order reaches a value — an `async <T>(…)` arrow's head comments (§Comment Attachment Differences).

**Key order alone is never a `_svelte_divergence`.** The fixture gate compares tsv's wire with the canonical parser's `expected*.json` as values, and a divergence's two files must differ as values ([fixture_overview.md §All Validation Rules](./fixture_overview.md#all-validation-rules), P2b, P4 and S17). The order itself is the AST schema table's (`crates/tsv_wasm/types/tsv_ast_schema.json`, each entry's fields in wire order), held by `npm run schema:audit` — every object of every fixture document in its entry's order, no duplicate key, and the table's child-bearing order against the one the oracle's files show ([audits.md §Schema Audit](./audits.md#schema-audit-schemaaudit)).

### Module dialect

**The import/export nodes take one shape in every document, and the oracles' two dialects of it are read as that shape — a normalization class, never a `_svelte_divergence`.** Svelte hands a `lang="ts"` component to acorn-typescript and any other to vanilla acorn, and the two spell the module nodes differently: acorn-typescript writes an `ImportExpression`'s second argument as a skip-if-empty `arguments` array and omits `attributes` with no `with` clause, vanilla acorn omits a `"value"` `importKind` / `exportKind`, and neither writes a `phase` the import does not have. tsv writes the full ESTree shape — typescript-estree's, and ESTree's stage 3 — everywhere:

- `ImportExpression.options`: always present, `Expression | null`;
- `attributes` on `ImportDeclaration`, `ExportNamedDeclaration` and `ExportAllDeclaration`: always present, `[]` with no `with` clause;
- `importKind` (`ImportDeclaration`, `ImportSpecifier`) and `exportKind` (`ExportNamedDeclaration`, `ExportDefaultDeclaration`, `ExportAllDeclaration`, `ExportSpecifier`): always present, `"value"` included;
- `phase` on `ImportDeclaration` and `ImportExpression`: always present, `'source' | 'defer' | null`.

Svelte's compiler reads either spelling (`remove_typescript_nodes` and its scope analysis test a kind against `"type"`, esrap prints both). An `expected*.json` stays the oracle's raw output; every place that compares tsv's wire with an oracle's first reads the oracle through one normalizer with that rule list — `arguments: [x]` becomes `options: x` in its place (`options: null` with neither key), and each absent key above is added with its empty value. It has two twins with the same rules, each tested: `tsv_debug`'s `oracle_dialect` (the fixture gate's P2b, P4 and S17, and `schema:audit`'s oracle-order read) and `benches/js/lib/oracle_dialect.ts` (`diff_asts`, so `corpus:compare:parse` and the parse-conformance gates, and `check:ast-types`' fixture cover). `imports` reads either spelling of `import()`'s second argument directly.

---

## Corrections Catalog

Cases where tsv intentionally produces different AST than Svelte. Fixtures use `_svelte_divergence` suffix.

**Corpus-scale enforcement**: `npm run corpus:compare:parse` deep-diffs tsv's
parse output against the canonical parsers on real codebases and classifies
diffs against this catalog (the `DOCUMENTED_MATCHERS` list in
`benches/js/lib/parse_divergences.ts` covers the divergences that parse on
both sides). Keep the two in sync: a new documented AST divergence gets a
matcher, and an unmatched corpus diff group is either a bug or a missing
catalog entry.

### CSS Corrections

- :nth-child(An+B of S) — Incorrect AST structure; Svelte reads the ` of ` into `Nth.value` (`"2n of "`, from its `REGEX_NTH_OF` terminator) and flattens `S` as sibling simple selectors of the Nth. Per [Selectors 4 §the-nth-child-pseudo](https://drafts.csswg.org/selectors/#the-nth-child-pseudo) the `S` in `:nth-child(An+B [of S]?)` is a nested `<complex-real-selector-list>` scoped to the nth term, so tsv keeps `Nth.value = "2n"` with `S` under a `Nth.selector` field (matcher `nth_of_structure`) — [nth_child_of](../tests/fixtures/css/selectors/pseudo_class/nth_child_of_svelte_prettier_divergence/). A non-ASCII space at the `of` juncture (`of<NBSP>.b`, `2n<NBSP> of`) is the same divergence one character over: Svelte folds the run into the value with the ` of ` (`"2n of<NBSP>"`, its `\s+of\s+` being a JS regex), where tsv's gap absorbs it and the value stays `"2n"` — [nth_nbsp_of](../tests/fixtures/css/selectors/pseudo_class/nth_nbsp_of_svelte_prettier_divergence/); a VT / FF there (`2n + 1<VT>of<VT>.b`) is the same fold with an ASCII member, whose formatting side is the `_prettier_divergence` [nth_control_whitespace](../tests/fixtures/css/selectors/pseudo_class/nth_control_whitespace_svelte_prettier_divergence/). The same nesting applies when `S` is a bare `<number>`/`<an+b>` term (`2n of 123`), which both parsers over-accept as an `Nth` (the `in_pseudo_args` production, parsed like a direct `:is()` arg) — [nth_child_of_number](../tests/fixtures/css/selectors/pseudo_class/nth_child_of_number_svelte_divergence/). With a hex escape in `S`: [nth_child_of_escaped_hex](../tests/fixtures/css/selectors/pseudo_class/nth_child_of_escaped_hex_svelte_prettier_divergence/).
- Negative An+B in :nth-child() — Svelte's `:nth-child` reader over-rejects spec-valid negative forms (`-3`, `-2n`, `-2n - 3`, `-0`; a bare negative `<integer>`, a negative `<n-dimension>`, or `<n-dimension> ['+' | '-'] <signless-integer>` per [css-syntax-3 §An+B](https://drafts.csswg.org/css-syntax/#anb-microsyntax)) while accepting the leading-`-n` and `+`-tailed forms. tsv's lenient `:nth-child` reader follows the spec (matching prettier, format-stable) — [nth_child_negative](../tests/fixtures/css/selectors/pseudo_class/nth_child_negative_svelte_divergence/)
- Leading `-n` An+B in :nth-child() — the accept-but-mis-parse sibling of the row above: Svelte reads `-n` / `-n - 3` as a `TypeSelector` / flattened type-selector+combinator chain (only the `+`-tailed `-n + 6` reads as one `Nth`), where tsv reads a single spec-conformant `Nth` — [nth_child_leading_n](../tests/fixtures/css/selectors/pseudo_class/nth_child_leading_n_svelte_divergence/)
- Comments in :nth-\*() args — Rejected (`css_expected_identifier`) except before the An+B — [nth_comment](../tests/fixtures/css/selectors/pseudo_class/nth_comment_svelte_prettier_divergence/)
- Comments splitting a :nth-\*() An+B term (`2n /* c */ + 1`, `2n + /* c */ 1`) — the same rejection one position further in, and where the term has a type-selector reading (`n`, `-n`) parseCss's fallback **accepts** it as a selector list instead. Per [css-syntax-3 §4](https://drafts.csswg.org/css-syntax/#consume-comment) a comment is consumed to nothing, so the An+B microsyntax never sees one and tsv reads a single spec-conformant `Nth` through either interior gap — the same accept-but-mis-parse family as the leading-`-n` row above (and, for its rejecting spellings, the negative row's over-rejection) — [nth_comment_in_term](../tests/fixtures/css/selectors/pseudo_class/nth_comment_in_term_svelte_prettier_divergence/)
- Comments at combinator boundaries — Rejected (`css_expected_identifier`); tsv accepts them as inter-token trivia (CSS Syntax 3 — removed at tokenization, producing no token, not even whitespace) in every position — descendant/child/sibling gap (`div /* c */ p`), before/after an explicit combinator, glued between compound members (`.a/* c */.b`), and a `:has()` relative-selector leading combinator. tsv normalizes the gap spacing to a single space (prettier freezes it — a `_prettier_divergence`, see [conformance_prettier_css.md §CSS: Comments](conformance_prettier_css.md#css-comments)) — [combinator_comment](../tests/fixtures/css/selectors/combinator_comment_svelte_prettier_divergence/). Beside a hex escape the comment changes nothing about its terminator: [escaped_hex_descendant_comment](../tests/fixtures/css/selectors/escaped_hex_descendant_comment_svelte_divergence/).
- Glued comment run in a compound — Rejected (`css_expected_identifier`); tsv keeps `.a/* c *//* d */.b` a compound (two adjacent glued comments are inter-token trivia, not a descendant) and emits the run verbatim. Prettier agrees it's a compound but relocates the `{` (a `_prettier_divergence`, see [conformance_prettier_css.md §CSS: Comments](conformance_prettier_css.md#css-comments)) — [compound_comment_run](../tests/fixtures/css/selectors/compound_comment_run_svelte_prettier_divergence/)
- Comments between `::part()` names — Rejected (`css_expected_identifier`); a comment in an interior gap (`::part(a /* c */ b)`) reads as whitespace and splits the identifier run in Svelte's scanner, while tsv accepts it as inter-token trivia (CSS Syntax 3) and normalizes the gap to a single space (prettier freezes it — a `_prettier_divergence`, see [conformance_prettier_css.md §CSS: Comments](conformance_prettier_css.md#css-comments)). The edge positions (before/after the run) are accepted by parseCss — see [part_comment](../tests/fixtures/css/selectors/pseudo_element/part_comment_prettier_divergence/) — [part_interior_comment](../tests/fixtures/css/selectors/pseudo_element/part_interior_comment_svelte_prettier_divergence/)
- Consecutive combinators (`> > .a`, `+ ~ .d`, glued `>>.a`) — parseCss **collapses** a run of combinators to its last: its `read_selector` never emits an empty relative selector, so on the second combinator it drops the earlier anchorless one. tsv **preserves** every authored combinator, emitting an empty-compound `RelativeSelector` per anchorless one (`+ ~ .d` → `[+, []]` then `[~, [.d]]`), so `expected_ours.json` carries relative selectors `expected_svelte.json` drops. The collapse is a lossy recovery tsv declines — the dropped combinator is authorship the future diagnostics layer needs, and in a relative context it silently *validates* the invalid selector (`:has(+ ~ .d)` → `:has(~ .d)`). Prettier also collapses (or freezes a glued run), so this is a `_prettier_divergence` too (see [conformance_prettier_css.md §CSS: Selectors](conformance_prettier_css.md#css-selectors)); a *trailing* combinator (`.a > > {}`) still rejects in both — [consecutive_combinator](../tests/fixtures/css/selectors/consecutive_combinator_svelte_prettier_divergence/)
- Comments inside an attribute selector — Rejected (`css_expected_identifier`); its reader does not tokenize comments in any interior gap. Per [css-syntax-3 §4](https://drafts.csswg.org/css-syntax/#consume-comment) a comment produces no token and selectors-4's `<attribute-selector>` is a token-level production, so tsv accepts one at every juncture (after `[`, either side of the matcher, either side of the `i`/`s` flag, before `]`) and normalizes the gap to single-space separation — glued to the brackets, and glued outright in the two whitespace-forbidden regions (a `<wq-name>`'s or an `<attr-matcher>`'s components). Prettier freezes any comment-bearing selector, so this is a `_prettier_divergence` too (see [conformance_prettier_css.md §CSS: Comments](conformance_prettier_css.md#css-comments)) — [interior_comment](../tests/fixtures/css/selectors/attribute/interior_comment_svelte_prettier_divergence/)
- Comments between a selector's **sigil** and the name it introduces (`./* c */cls`, `:/* c */hover`, `::/* c */before`, `:/* c */:before`) — Rejected (`css_expected_identifier`); tsv accepts. selectors-4's *white space is forbidden* list names exactly these junctures ("Between **any** of the components of a `<type-selector>` or a `<class-selector>`", "Between the ':'s, or between the ':' and `<ident-token>` or `<function-token>`"), and a comment is not a `<whitespace-token>` — so it is admitted where a space is not, and stays **glued**, the same rule as the `<wq-name>` separator below. tsv's compiler refuses these (`refuse_if_comment`), so the parser's acceptance adds no over-acceptance. Prettier's freeze agrees on every glued form; only the pseudo-name case fold diverges, so this is a `_prettier_divergence` too (see [conformance_prettier_css.md §CSS: Comments](conformance_prettier_css.md#css-comments)) — [sigil_comment](../tests/fixtures/css/selectors/sigil_comment_svelte_prettier_divergence/)
- Comments splitting a `<wq-name>` namespace separator (`svg/* c */|rect`, `svg|/* c */rect`, and the `*|` / `|` prefix forms) — Rejected (`css_expected_identifier`); tsv accepts, per the spec. The comment stays **glued**: selectors-4 forbids white space "between any of the components of a `<wq-name>`" (tsv rejects `svg |rect` too), and a comment is not a `<whitespace-token>` — the same rule that keeps `.a/* c */.b` a compound. Prettier's freeze lands on the same output, so the single-comment forms have no prettier divergence; a glued **run** does (it relocates the `{`) — [separator_comment](../tests/fixtures/css/selectors/namespace/separator_comment_svelte_divergence/), [separator_comment_run](../tests/fixtures/css/selectors/namespace/separator_comment_run_svelte_prettier_divergence/)
- Unknown functional pseudo with a non-selector argument (`a:foo(1 + 2)`, `a::foo('x', 1)`, `a:foo(f(1 2))`) — Rejected (`css_expected_identifier`): parseCss reads every unknown pseudo's argument as a selector list. Per [Selectors 4 §pseudo-classes](https://drafts.csswg.org/selectors/#pseudo-classes) a functional pseudo is `: <function-token> <any-value> )`, and css-syntax-3's `<any-value>` admits any tokens but a bad string, a bad url and an unmatched `)` / `]` / `}`, so tsv keeps the argument whenever it is not a selector list running to the `)`. Only acceptance diverges: the wire keeps Svelte's shape, `args: null` on a pseudo-class and no `args` key on a pseudo-element; an empty, whitespace-only or comment-only argument, an unmatched bracket, a bad url and a bad string reject on both sides. Formatting: [conformance_prettier_css.md §CSS: Selectors](conformance_prettier_css.md#css-selectors) — [unknown_non_selector_args](../tests/fixtures/css/selectors/pseudo_class/unknown_non_selector_args_svelte_prettier_divergence/)
- Attribute namespaces `[ns|attr]` — Not supported — [namespace](../tests/fixtures/css/selectors/attribute/namespace_svelte_divergence/)
- An escaped `|` in an attribute selector's namespace prefix (`[a\|b|attr]`) — Rejected with the rest of the attribute-namespace family; tsv accepts, reading the escape's payload as prefix *content* (css-syntax-3 §4.3.7) and taking the **next** `|` as the `<wq-name>` separator. The prefix is emitted verbatim and half-decoded on the wire, like every other selector name. Prettier loses content here (a `_prettier_divergence`, see [conformance_prettier_css.md §CSS: Selectors](conformance_prettier_css.md#css-selectors)) — [namespace_escaped_prefix](../tests/fixtures/css/selectors/attribute/namespace_escaped_prefix_svelte_prettier_divergence/)
- No-namespace `|element` / `|*` — Not supported; tsv accepts, per selectors-4's `<ns-prefix>`. Svelte's `TypeSelector` carries `namespace` only when a prefix is written (`svg|a` → `"svg"`, `*|a` → `"*"`), so tsv extends the same field to the empty prefix: `namespace: ""`. An absent key stays a bare `a` — any namespace, or the default one — which the spec reads differently from `|a`, no namespace — [no_namespace](../tests/fixtures/css/selectors/namespace/no_namespace_svelte_divergence/)
- Forgiving :is()/:where() — Strict parsing (should be forgiving); tsv drops both syntactically invalid items (`.`, `[`) and contextually invalid ones (known syntax in the wrong place — e.g. an `An+B`/`of S` term, valid only in `:nth-*()`, so `:is(2n of)` → empty), while Svelte fails the whole parse — [forgiving_is_where](../tests/fixtures/css/selectors/forgiving_is_where_svelte_divergence/)
- Forgiving :is()/:where() dropped-item newline — the formatter side of the row above: a dropped invalid item spanning a newline (`:is(.a > .⏎> .b)`) has its preserved verbatim text's whitespace runs (including the newline) collapsed to single spaces, matching prettier (which collapses whitespace inside a selector) — the same rule tsv applies to every other selector-argument position. Parser behavior is unchanged from the row above (the item is still dropped from the AST) — [forgiving_is_where_newline](../tests/fixtures/css/selectors/forgiving_is_where_newline_svelte_divergence/)
- Empty-after-comment declarations — Rejected (`css_empty_declaration`) — [comment_empty_value](../tests/fixtures/css/tokens/comments/comment_empty_value_svelte_divergence/)
- `;` inside a function value (`prop: fn(a; b)`) — Rejected (`css_empty_declaration`); the inner `;` is truncated as a declaration terminator, but per CSS Syntax 3 a `;` inside a `fn(…)` simple block is block content — tsv (and prettier) keep the declaration whole — [function_semicolon](../tests/fixtures/css/values/function_semicolon_svelte_divergence/)
- `;` inside a simple block or `var()` fallback (`(x;y)`, `[x;y]`, `var(--d, ;)`) — Rejected (`css_empty_declaration`); the same class as the function case, extended to `()` / `[]` simple blocks and the `var()` fallback — all balanced units per CSS Syntax 3, so an inner `;` is content — tsv (and prettier) keep the declaration whole — [balanced_semicolon](../tests/fixtures/css/values/balanced_semicolon_svelte_divergence/)
- A stray `;` in a block (`a { color: red;; }`, `a { b {}; }`, `@media x { a {}; }`, `@font-face { src: x;; }`) — Rejected (`css_empty_declaration`, or `expected_token` ahead of a rule); per CSS Syntax 3 a block's contents discard a `;` (an empty declaration), and prettier drops it, so tsv skips it in a style rule's block and an at-rule's alike. No input holds it as a format fixed point, so the normalization rides as the `unformatted_stray_semicolon` variant of [block_stray_semicolon](../tests/fixtures/css/at_rules/block_stray_semicolon/) and the acceptance is pinned in [`tests/css_stray_block_token.rs`](../tests/css_stray_block_token.rs)
- `<general-enclosed>` `@supports` condition with `;` (`@supports (margin: 0;)`, `@supports foo(a; b)`) — Rejected (`css_empty_declaration`); per CSS Conditional 3 a `<general-enclosed>` = `(<any-value>)` / `fn(<any-value>)` admits any balanced token run incl. `;`, so it parses (evaluates false) — tsv (and prettier) keep it stable — [supports_general_enclosed](../tests/fixtures/css/at_rules/supports_general_enclosed_svelte_divergence/)
- Block-valued custom properties — Rejected (`css_expected_identifier`) — [block_value](../tests/fixtures/css/values/variables/block_value_svelte_prettier_divergence/)
- Brace block inside a custom property's value (`--a: a{1.5}c(2.5)`) — Rejected (`css_expected_identifier`); tsv accepts, per css-syntax-3 §"Consume a declaration" (a custom property keeps the original text of its tokens; only a non-custom property refuses a top-level `{}`-block beside any other value, and both parsers reject `b: a{1.5}c`), and formats it as prettier does — [brace_block](../tests/fixtures/css/values/operators/brace_block_svelte_divergence/)

### CSS Parser Corrections (corpus-enforced)

Corrections where the divergent input is not a **format fixed point**, so no
fixture can exist (the Core Invariant requires an input both formatters leave
alone — and the one that normalizes the trigger away is as often tsv as prettier:
`color/* c */: blue` is prettier-stable, but tsv respaces it) — the corpus AST
differential (`npm run corpus:compare:parse`) is the regression oracle, via
the `DOCUMENTED_MATCHERS` named below. What bytes cannot pin, a Rust test can:
`tests/css_property_gap_comment_wire.rs` holds the property-gap reading as a
_relation_ between parses (the two spellings agree for tsv and disagree for
`parseCss`), which is also the live gate on the oracle claims below.

- **Declaration tokenization garbage** (matcher `css_declaration_tokenization`;
  corpus oracles `prettier/tests/format/css/empty/empty.css`,
  `prettier/tests/format/css/comments/declaration.css`). Svelte's
  `read_declaration` produces corrupt declarations in two adjacency cases tsv
  parses per spec: a stray semicolon (`border-box;;`) becomes a declaration
  with `property: ";"` that swallows the next declaration into its value
  (tsv skips the empty declaration, CSS Syntax 3 §5.4.4, in a style rule's
  block or an at-rule's), and a comment
  touching the property name (`color/* c */:`) yields `property: "color/*"`
  with the comment tail leaking into the value, because `read_until` scans to
  the first whitespace — which sits _inside_ the comment (tsv tokenizes the
  comment; the comment-between-property-and-colon _quirk_ with whitespace,
  `color /* c */ :`, is still replicated — see
  `split_declaration_svelte_compat`). **The line between correcting and
  replicating is information LOSS, not the slip's severity**: both readings come
  from the same comment-blindness in `read_declaration` (the corrected one from
  `read_until`, the replicated one from the `parser.allow_whitespace()` sitting
  where the file's own `allow_comment_or_whitespace` would go, which is why
  `eat(':')` fails and the colon lands in the value). But the leaked colon keeps
  every byte — the comment is still captured, the `:` is still in the value
  string — so a consumer can undo it, while the garbage property **destroys** the
  comment (it appears in no `comments` entry at all) and cannot be undone without
  re-lexing the source. The comment case also moves the
  stylesheet's flat `comments` array: a comment swallowed into a property token
  is never captured on the canonical side, so tsv emits it plus every later
  comment at a shifted index, carrying its `value` and `position` along. That
  is the same divergence read through the newer field, not a second one, so the
  matcher absorbs the stylesheet's `comments` array (a CSS document's root list, a
  Svelte document's `css.comments` — never a Svelte root's JS `comments`) from the
  first comment at or past the first garbage declaration on — one insertion renumbers the whole tail,
  which no per-index scope could follow, while a comment ahead of the garbage pairs
  with its own and must still agree. The insertion direction is pinned at the **array** (ours
  must be the longer side, and a `comments` array missing on tsv's side stays
  undocumented), never per entry: `position` is a `CSSComment`'s one optional
  field — Svelte sets it only on a comment captured by `read_value` — so a shifted
  pair reports it as a value mismatch, an extra, _or_ a missing field depending
  on which side's comment carries it.

**Boundary whitespace is JS `\s`.** `parseCss` skips whitespace through the template
parser's `allow_whitespace()`, which is spelled in JS, so `<NBSP>`, every `Zs`,
`<LS>`, `<PS>` and `<ZWNBSP>` separate tokens wherever that skip runs — while its
`read_identifier` takes every code point ≥ U+00A0 as identifier content. Which rule applies
is decided by ORDER, and tsv mirrors the order rather than the class: the **lexer** keeps
reading those code points as identifier content (which is what a declaration value needs, and
what a name glued to its `.` / `#` / `:` / `|` / `@` sigil needs — there Svelte calls
`read_identifier` with no skip in front of it), and the **parser** steps the run back off at
each juncture where an `allow_whitespace()` would have run first, through
`CssParser::skip_boundary_whitespace`. Only the parser knows which juncture it is at, which
is why the class cannot live in the lexer.

The junctures are one entry per position `parseCss`'s two skips occupy: a selector-list
start, after a `,`, after a `;`, each child of a stylesheet / style-rule / at-rule block and
the gap before that block's `}`, the **compound break** after every simple selector, a
combinator's two gaps (the one before its symbol and the one after it, comments included), a
pseudo-argument list's start and the gap before its `)`, the attribute selector's `[`,
matcher→value, value→flags and flags→`]` gaps, and a declaration's property→colon gap
(`read_declaration` ends the property at the first JS-`\s` code point and skips to the
colon). The compound break is the one that also needs a *replacement*:
`read_selector` ends the compound there and `read_combinator` turns the same run into a
descendant combinator, so tsv breaks and materializes the combinator together — doing only the
first makes `&<NBSP>b` and `*<NBSP>b` parse errors.

`allow_comment_or_whitespace` is a **loop**, so a comment does not end a juncture: whitespace,
comment, whitespace, … is one gap. tsv splits each comment's *disposition* out to its site
(register it, push it as a block child, leave it for the caller), so every such site steps the
boundary run on **both** sides of the comment it consumes — through
`CssParser::skip_boundary_whitespace_registering_comments`, and through the boundary-aware
lookahead (`peek_past_boundary_whitespace`) that predicts the same skip. A lookahead whose
whitespace class is narrower than the skip it predicts is the same defect as one wider than the
lexer's.

A boundary run is **one** run however its members are spelled: `<NBSP><SP>` is a single
`allow_whitespace()` there, so the skip loops over both classes and the printer's
preservation scans back over both. The **formatter** keeps every non-ASCII member
(`preserved_boundary_ws`) rather than replacing the run with its own indentation — the AST
mirrors Svelte, the printer emits the author's members, the same call the escaped-selector
names make, and dropping one would read as `content_lost` to the corpus safety check. A gap
holding a run is printed as a **sequence of items in source order, in place** — the members,
and the gap's comments with them — and the ASCII whitespace between two items, or at an
edge, is **one space per stretch**: never a tab, a double space or a line break, and never
nothing where the author wrote something, nor something where they glued. So
`<NBSP><TAB><NBSP>` → `<NBSP><SP><NBSP>`, `<ZWNBSP>⏎a` → `<ZWNBSP><SP>a`, `a <ZWNBSP>{`
stays `a <ZWNBSP> {`, and `a <NBSP>/* c */:hover` stays as written. To css-syntax-3, whose
whitespace is ASCII only and to which a comment is nothing, that spelling IS the
tokenization (`<NBSP><NBSP>` is one identifier, `<NBSP> <NBSP>` two; `<NBSP>/* c */:hover` a
compound, `/* c */ <NBSP> :hover` a descendant), and a line break carried inside the
printer's text is one the doc renderer neither indents after nor counts — the anchor lands
at column 0. The run's ASCII head against a regenerated line or separator, and
its edge against a delimiter it may touch (`(`, `,`, `)`, `]`), are the printer's. The rule
holds at every CLAIMED juncture. A prelude the parser reads verbatim (`@layer`, `@page`,
`@keyframes`, a condition prelude it cannot structure) keeps its INTERIOR as written, raw
whitespace included, exactly as the member-free spelling does; its two ends — which
`parseCss` trims away — are gaps like any other. This is prettier's answer wherever prettier
keeps the run. Prettier
also drops the run outright at many junctures — inside a `[` (`[<NBSP>a]` → `[a]`), the
property→colon gap (`top <NBSP>: 0` → `top: 0`), a compound break after a non-name
(`*<NBSP>c` → `* c`), a rule's pre-`{` gap behind a comment (`a /* c */ <NBSP> {` →
`a /* c */ {`), a `selector()` argument's tail behind a comment, a `@custom-selector` head, among others — and
wherever it drops or relocates the run, tsv keeps the character in place: a content difference tsv will not copy.

`<NEL>` (U+0085) is `White_Space` to Rust and **not** JS `\s`, so like every C1 control it is
whitespace to neither: content in the text `parseCss` scans raw (a property, a value, a bare
attribute value, a prelude), rejected in a selector's name, and the end of an at-rule's, whose
prelude it opens. An escaped one is a name's own code point.

A skip and a preservation are **one change**: the printer regenerates most of these gaps from
parts rather than copying source, so a juncture the parser steps a run at with no matching
`preserved_boundary_ws` / `spell_gap` trades a graceful over-rejection for content
loss, the worse of the two. The two claims **partition** each gap — a backward scan takes the
run contiguous with the anchor (with a FLOOR wherever the previous node's span can end inside
the run, or it re-emits a character the preceding NAME already carried, `a<NBSP>> b`), and a
forward sweep bounded at that run's start takes what a comment or a combinator symbol strands
earlier in it (`a <NBSP>/* c */ b`). Three corollaries the class keeps re-teaching: a gap gate
keyed on COMMENTS blinds the preservation sharing it; a printer scan that locates a part by
stepping trivia owes the boundary class too (one that does not reports the RUN as the part's
start); and a run emitted flush against a NAME glues into it, so every claim whose left
neighbour can be a name puts an ASCII space ahead of the run — flush is safe only against a
`,`, `{`, `)`, `]` or quote. ⚠️ That last one is **five** claims, not one: the attribute
selector's `[name<HERE>]`, a selector list's `,` (`a.x <NBSP>, c`), an explicit combinator's
symbol (`a <NBSP>> b`), a pseudo-argument list's `)` (`:is(a <NBSP>)`), and every interior gap
of the commented attribute rebuild (`[a/* c */ <NBSP>=b]`). Reading it as one was itself a
live bug at the other four, and a bad trade: the drop it replaced still SELECTED, where
`a<NBSP>` matches nothing and is its own fixed point, so no gate can see it.

A fourth corollary runs the other way — a rebuilt head must not keep the run the claim beside
it restores. A printer-facing `str::trim` is Unicode `White_Space`, which agrees with this
class on every member **but `<ZWNBSP>`** (`Cf`, not `White_Space`, yet squarely inside JS
`\s`), so `a { color<ZWNBSP>: red }` and `@container name <ZWNBSP>(…)` kept the character
inside the head *and* emitted it beside — doubling the run on every pass. Both trims ask
`is_boundary_whitespace` now. The lesson generalizes past this pair: a probe that tries one
member of the class proves nothing about the other four.

**The printer restores at every selector juncture, at every rebuilt block-child head** — a
declaration's property, an at-rule's `@`, a comment's `/*` — **in the property→colon gap on
either side of a comment, at a block's tail before its `}`, at every gap of a
`@supports` / `@container` condition prelude, at both ends of every at-rule prelude, at every
structural gap of an `@scope` prelude and in its clauses, at `@custom-selector`'s gaps, at an
`@import` prelude's value gaps, and in a media query list's entries.** A prelude's gaps are
not `allow_whitespace()` junctures to `parseCss`, which reads the prelude raw and trims it;
they are the prelude READER's, which steps a run where the lexer read it as an identifier no
production starts with (or rejected `@scope <NBSP> (.a)` outright), and every such step has
its claim. The one known position that drops the run: the stylesheet's own trailing
whitespace (the outermost gap has no following construct, and a Svelte `<style>` host trims
the island's tail before writing it). Two members of the class
are also LINE TERMINATORS to tsv's shared line table (`<LS>`, `<PS>`), so preserving one
beside a regenerated newline read as a blank line on the next pass; the CSS printer's
blank-line question confirms the table's answer against a class that stops at `<LF>` /
`<CR>`. ⚠️ That confirm is prettier's `isNextLineEmpty` transcribed — positional, and
`<FF>`-terminated — not css-syntax-3 §3.3, whose `<FF>`-is-a-newline rule reads like the
obvious authority and is the wrong oracle for a cosmetic blank line; the `<LS>` / `<PS>`
exclusion is its one deliberate departure, cataloged in
[conformance_prettier_css.md](./conformance_prettier_css.md).

**Three readers had a class narrower than `parseCss`'s, and each is closed the same way.**
None was a skip juncture: each was a *reader* whose own whitespace class was narrower than
the one `parseCss` uses in the same place, so closing it changed what a token *spans* rather
than where a skip goes — the reader ends the token where `parseCss` ends it and re-seats the
lexer there (`CssParser::resume_at`), and the ordinary skip steps the run it left standing.
The attribute selector's **value and case flag**: `read_attribute_value` ends a bare value at
the first JS-`\s` code point and `REGEX_ATTRIBUTE_FLAGS` reads letters only, where the lexer
read one identifier, so `boundary_split_offset` (`boundary_prefix_len`'s twin) finds the
split — `[a=b<NBSP>]` is the value `b`, `[a=b<NBSP>i]` the value `b` and the flag `i`,
`[a=b i<NBSP>]` the flag `i`. The **An+B scanner**, ASCII where `REGEX_NTH_OF` is a JS regex
(`:nth-child(2n<NBSP>)`). And the **declaration-vs-rule byte scan**, ASCII by design (it
declines what it does not model) but declining to a token lookahead that was the narrow one,
so `a { color <NBSP>: red }`'s run read as the identifier that should have been the `:` and
the declaration was rejected; the fallback is the boundary-aware lookahead, and a run in the
gap declines the declaration's byte head as well, so the gap is stepped by its token head
(`lex_declaration_head`) with `skip_boundary_whitespace_and_comments`.

⚠️ **Where the two readers tokenize a run differently, the printer keeps the bytes.** To
css-syntax-3 whitespace is ASCII only and the run is identifier content — a legacy tokenizer
reads `b<NBSP>` as one ident, and the current draft's narrowed "non-ASCII ident code point"
set makes the run a delim and the selector invalid either way — while to `parseCss` it is
the separator. Re-quoting the value (`[a='b'<NBSP>]`) or hoisting the run ahead of the flag
would move it out of the ident and emit a selector a browser drops where it matched the
input. So a bare value glued to a run stays bare (`[a=b<NBSP>]`, `[a=<NBSP>b]`), a flag glued
to a run stays glued (`[a=b<NBSP>i]`), and ASCII whitespace beside a run keeps its presence
as one space (`[a=b<NBSP> i]`, `color <NBSP>: red`) — `Printer::push_attribute_tail` and
`boundary_run_spelling`. Prettier drops the run outright at every one of these; the
divergence is cataloged in [conformance_prettier_css.md](./conformance_prettier_css.md)
(`css/selectors/attribute/tail_nonascii_space_prettier_divergence`,
`css/declarations/property_nonascii_space_prettier_divergence`).

The wire's **attribute value** is `read_attribute_value`'s `value.trim()` — JS `\s`, over a
quoted interior as much as a bare value, and blind to escapes — so `[a=' b ']` is the value
`b` and `[a=b\ ]` the value `b\` on both sides (`attribute_value_text`), while the printer
keeps the padding as content. A `<ZWNBSP>` leading or trailing a declaration VALUE is the
same correction one seam over: the wire's own trims are JS `\s` (`ast/convert/mod.rs`'s
`trim_wire_start` / `trim_wire_end`, mirroring `read_value`'s `value.trim()`) rather than
`str::trim`, which would keep a `<ZWNBSP>` `read_value` drops and delete a `<NEL>` it keeps.
The printer's property→colon trim is the same seam read from the other side and took the
same correction (`trim_property_part`); a class that moves on only one of them is the
doubling bug above.

Pinned by [css_boundary_whitespace.rs](../tests/css_boundary_whitespace.rs); found by
[wire:audit:terminators](./audits.md#wire-injection-audit-wireaudit).

### CSS Parser Scope & Error Model

**Goal: CSS-spec compliance. Near-term: match Svelte's `parseCss`.** tsv targets
standard CSS (CSS Syntax 3, Selectors 4, values/at-rules). The north star is full
CSS-spec conformance — grammar-correct _and_ implementing the spec's
**error-recovery** model (drop an invalid declaration/rule, keep parsing). The
immediate, enforced goal is **parity with Svelte's `parseCss`** on the conformant
subset: tsv is a drop-in replacement and Svelte's parser is the fixture baseline.
Where the two goals conflict on conformant input, Svelte-parity wins for now.

- **A wildcard custom-property name is accepted — a deliberate exception to spec-wins.**
  Tailwind v4 resets a theme namespace with `*` in a custom property's name (`@theme {
  --color-*: initial; }`, `--*: initial`). The spec gives a custom property a
  `<dashed-ident>` name and `*` is a `<delim-token>`, so a spec parser drops the
  declaration; `parseCss` reads the name with `read_until(/[\s:]/)` and accepts it, and
  prettier keeps it verbatim. Rejecting it would make tsv unusable on Tailwind v4 sources,
  so tsv widens exactly one thing: a **custom** property's name is an ident sequence's code
  points plus `*` (`--a-*-b`, `--a**`, `--*-a`, escapes included), anywhere a declaration
  may appear. The rest of the raw-scan difference below is untouched: a plain property's `*`
  (`*zoom`, the IE star hack — an explicit non-goal below — or `a*b`) and other
  punctuation in a custom name (`--a.b`, `--a+b`) still reject. The wire `property` is the
  raw name, as `parseCss`'s; the internal AST's is decoded like every other property —
  [css/values/variables/name_wildcard](../tests/fixtures/css/values/variables/name_wildcard/).
- **A declaration's property and value are RAW SCANS in `parseCss`, and identifier TOKENS in
  tsv — a deliberate difference.** `read_declaration` reads a property with
  `read_until(/[\s:]/)` and a value with `read_value`, so *any* character that is neither
  JS-`\s` nor the delimiter is content: canonical accepts `%top`, `!top`, `(top`, `1top` and
  `+top` as property names. tsv reads an identifier token there and **rejects** all five:
  the prefix is a stray token in front of the name (the stray-token rule below), or `+`
  opening a nested rule's relative selector. None of them is a property name, and a browser
  drops each declaration whole, so tsv neither keeps them as `parseCss` does nor reads past
  the prefix to the live `top`. (The property's *end* is not part of this difference:
  `read_until`'s JS `\s` is what a boundary run is to the parser's skip, so
  `color <NBSP>: red` is the property `color` on both sides — the boundary-whitespace rule
  above.)

- **Current behavior is hard-fail; recovery is the target, not the design.**
  Today tsv **errors on the first invalid construct**, which aborts the whole
  stylesheet — so one bad rule currently discards the file's valid rules too. That
  is a way-station: a spec-compliant parser drops only the offending
  declaration/rule and keeps going (CSS Syntax 3's _consume a declaration_ /
  _consume a block's contents_, §5.5 — a missing colon is a parse error that
  "returns nothing," and the block skips the item rather than aborting). The
  throw-don't-recover model is inherited from Svelte — but tsv is _stricter_
  than `parseCss`, not equal to it: `parseCss`'s declaration reader is
  colon-optional and scan-based (`read_declaration`), so it **lenient-accepts**
  malformed `prop value;` — and even `//`-comment — lines as `{property, value}`
  nodes that tsv rejects. prettier/postcss rejects most of those same lines (it reads
  a `//x: y;` line as the property `//x` and keeps it as written), so tsv's
  stricter parse currently tracks the _formatter_ oracle; spec error recovery
  matches **neither** oracle (parseCss keeps the bad declaration, prettier rejects
  the whole file) and is tracked as future work. A `//` where a block expects a
  declaration, a nested rule or the `}` — or where a rule expects a selector or its
  `{` — is rejected at the `//` with `CSS has no '//' comments; use '/* ... */'`,
  including the spellings parseCss reads as a declaration (`//x: y;`,
  `color: red; // c: d;`): read past, they would turn an inert line into a live
  declaration —
  [line_comment_declaration](../tests/fixtures/css/comments/line_comment_declaration_svelte_divergence/).
  Any other stray token where a style rule's block expects a declaration, a nested rule or
  the `}` — `/`, `)`, `%`, `!`, a number, a string, a `{` — is rejected at the token with
  `Unexpected token in rule block`, as an at-rule's block rejects one
  (`Unexpected token in @media block`), including where parseCss reads it as a declaration's
  property (`/ color: red;`, `%top: 1px`): read past, it would leave what follows to parse as
  a live declaration (`color: red`, `top: 1px`) that a browser drops whole —
  [stray_token](../tests/fixtures/css/declarations/stray_token_svelte_divergence/). A `;`
  there is no stray: it is an empty declaration, which both block kinds discard
  (css-syntax-3, as prettier drops it).
- **A corpus "CSS failure" is usually a deliberate rejection, not a gap.** In the
  benchmark corpus tsv parses a lower share of `.css` than prettier/biome/oxfmt,
  but that gap is **scope, not deficiency**: those tools run the lenient PostCSS /
  `postcss-scss` / `postcss-less` stack; tsv does not. The rejected files are
  overwhelmingly the non-goal dialects listed under "Explicit non-goals" below.
  "Skipped CSS" is **not** a synonym for "SCSS" — most are other non-CSS dialects.
- **A leading combinator is accepted in every context (contextual invalidity,
  deferred to diagnostics).** A complex selector may begin with a combinator
  (`> span {}`, `+ p {}`, `~ p {}`) at the top level, in an `@media`/`@supports`/
  `@layer` body, in a functional pseudo-class arg (`:not(> .a)`, `:is(> .a)`,
  `:where(> .a)`), and in an `@scope` prelude (`@scope (> .b)`, `to (> .b)`).
  Outside a relative-selector context (nesting, `:has()`, the `@scope` *body*) a
  leading combinator has no anchor element, so it is spec-invalid per Selectors 4
  (a top-level `<complex-selector>` / non-relative `<scope-start>`/`<scope-end>`
  cannot lead with `>`/`+`/`~`). But this is a **contextual** invalidity — valid
  combinator grammar in an invalid position — not a malformed token, so tsv parses
  it into the same `RelativeSelector`-with-combinator AST Svelte's `parseCss`
  produces (dropping the empty implied anchor, exactly as `read_selector` does) and
  defers the "no anchor here" judgment to the future diagnostics layer. This is the
  same permissive-parser posture tsv takes for TS early-errors: Svelte's own
  *validator* (a stage tsv doesn't run) rejects these with `css-selector-invalid` —
  they are its `validator/samples/css-invalid-combinator-selector` fixtures, which
  its *parser* accepts — and prettier formats them unchanged. A **trailing**
  combinator (`p > {}`, a combinator with nothing after it) is a genuine parse
  error both parsers reject. A **run** of consecutive combinators (two or more with
  no compound between them — `> > .a`, `+ ~ .d`, glued `>>.a`) is a separate matter:
  parseCss *collapses* the run (dropping all but the last combinator), while tsv
  **preserves** every authored combinator — a deliberate `_svelte_prettier_divergence`
  cataloged in [§CSS Corrections](#css-corrections) above. Distinct from the
  grammar-invalid tokens/values in the bullet below, which tsv still rejects. Fixture:
  [css/selectors/leading_combinator](../tests/fixtures/css/selectors/leading_combinator/input.svelte).
- **The "Svelte over-accepts" cases are not a tsv correctness win.** Svelte
  accepts some grammar-invalid CSS that tsv rejects — an invalid attribute
  case-flag (`[type=a x]`; Selectors 4 allows only `i`/`s`), a function token as
  an attribute value (`[id=func("foo")]`), a `url` keyword split across whitespace
  in `@import`, and a
  backslash immediately before a newline outside a string
  (`color: red\` + newline — an invalid escape per CSS Syntax 3 §4.3.7; Svelte
  reads the `\` into the value, and prettier never converges on it). tsv is
  **grammar-stricter**, but _not_ more spec-correct: the spec
  neither keeps these (Svelte's leniency is wrong) nor aborts the file (tsv's
  hard-fail is wrong) — it drops the bad rule and keeps the rest. All of these
  differ from the spec; recovery is the resolution that subsumes both, and until
  then these stay documented near-term divergences from Svelte. (A backslash at
  **end of input**, by contrast, is rejected by both parsers — pinned by the
  `input_invalid_escape_eof_*` files in
  [css/tokens/escapes/escape_eof](../tests/fixtures/css/tokens/escapes/escape_eof/input.svelte).)
- **`::part()`'s ident-run model makes one over-rejection load-bearing for the
  WIRE.** tsv models `::part( <ident>+ )` per CSS Shadow Parts — an ident run,
  not selectors — so it rejects the comma form `::part(a, b)` that `parseCss`
  accepts. That acceptance is incidental: `parseCss` reads *every* pseudo-element
  argument with `read_selector_list`, so the comma list falls out of the generic
  reader rather than out of a `::part` grammar, and tsv's rejection is
  spec-correct. What makes revisiting it more than a verdict change is the public
  AST: `write_part_args` **projects** the internal ident run onto `parseCss`'s
  `PseudoElementSelector.args` selector-list shape (see [§CSS Compat
  Behaviors](#css-compat-behaviors)), and that projection can synthesize only
  descendant-combinator chains of `TypeSelector`s. Widening the parser to accept
  the comma form without widening the projection would emit a **wrong AST**, not
  merely a different accept/reject — the two move together or not at all.

**Explicit non-goals.** Preprocessor and vendor dialects — SCSS/Sass, LESS, CSS
Modules, PostCSS plugin syntax, YAML front-matter, and IE hacks (`*zoom`,
`_width`, `+color`, `color: red\9`) — are **permanent** non-goals. tsv targets the
CSS spec, not these dialects, and will not add handling to parse or preserve them.
This is distinct from error recovery: recovery is about not letting one invalid
construct abort an otherwise-valid _standard-CSS_ file; these dialects are input
tsv never chases regardless.

Non-standard `.css` is auto-classified into `expected errors` by the corpus
comparator (`benches/js/lib/divergence/expected_errors.ts`).

### Svelte Template Corrections (corpus-enforced)

Like the CSS section above: not prettier-stable (or not expressible) as fixture
inputs, so the corpus AST differential is the regression oracle.

- **each-`as` stale `loc.end`** (`loc` tolerance row `each_as_stale_loc`; corpus oracles
  `svelte.dev` DocsContents.svelte, ConsoleLine.svelte). Under `lang="ts"`,
  Svelte parses an `{#each}` head it hands to acorn — any expression but a plain
  identifier or member chain, which it reads itself — such as
  `{#each contents ?? [] as section}` by letting the TS parser
  read `contents ?? [] as section` as an as-expression, then unwraps it —
  patching the expression's `end` _offset_ back to `contents ?? []` but leaving
  `loc.end` at the as-expression's end (the column after `section`). tsv's
  `loc` agrees with the corrected offset. The row is scoped to EachBlock
  `expression.loc.end` entries whose oracle point names the end of the swallowed
  `as` type — past the `as` keyword (whitespace and comments ahead of it are trivia,
  `a ?? b /* c */ as item`), at or before the binding's end, on a token
  boundary; offsets and `loc.start` are never absorbed, so a real loc bug still
  surfaces as undocumented.

- **each-`as` unwound `end` inside a closing paren** — the same unwind's *offset* half,
  pinned by a fixture rather than the corpus (no real code in it holds the shape). When the
  node the unwind unwraps is parenthesized (`{#each a || (b as A) as item}`,
  `cond ? a : (b as A)`), acorn has already dropped the grouping parens, so the `end` Svelte
  patches onto the head expression stops before the `)`, inside the expression's own
  source. tsv reads the separator directly and ends the head at its `)`. prettier-plugin-svelte
  prints from Svelte's offset and loses the `)` — [conformance_prettier_svelte.md §Svelte:
  each-head parenthesized tail under `lang="ts"`](./conformance_prettier_svelte.md#svelte-each-head-parenthesized-tail-under-langts).
  Pinned by
  [each/ts_head_paren_tail](../tests/fixtures/svelte/blocks/each/ts_head_paren_tail_svelte_prettier_divergence/).

- **Typed block-pattern `end`** — reproduced; its `loc.end` is not. Svelte's
  `read_pattern` (`1-parse/read/context.js`) handles a typed block binding two
  different ways, and tsv matches both spans. For a plain identifier
  (`{#each xs as item: T}`) it returns the identifier with `start`/`end`
  untouched and the annotation as a sibling field — so the binding's span covers
  only the name, unlike an ordinary TS binding identifier, whose span is
  tail-anchored over its `: T`. For a **destructuring** pattern
  (`{#each xs as { a }: T}`, `{:then { a }: T}`, `{:catch { a }: T}`) it patches
  `expression.end = typeAnnotation.end` and leaves `expression.loc` at the
  bracket. tsv keeps the internal span on the bare pattern and widens the emitted
  `end`, via a `max` in the wire writer, so a plain signature parameter — whose
  span already covers its annotation — is unaffected; its `loc.end` follows the
  widened `end`, as every `loc` follows its own offsets (the `loc` row below).
  The binding-pattern interior-comment attachment is the family's other matched
  member (see [conformance_prettier_svelte.md §Svelte: destructuring binding-pattern
  comments](./conformance_prettier_svelte.md#svelte-destructuring-binding-pattern-comments)). Pinned by
  [each/typed_context_destructured](../tests/fixtures/svelte/blocks/each/typed_context_destructured/)
  and [await/typed_value_destructured](../tests/fixtures/svelte/blocks/await/typed_value_destructured/).

- **`loc` follows one definition, and Svelte's `loc` quirks are not reproduced.**
  tsv's `loc` is the line and column of each object's own `start`/`end`, on one
  `\n`-only line table for the whole document
  ([architecture.md §`loc` lines](./architecture.md#loc-lines-one-rule-per-document)).
  Svelte's wire departs from that in the places below — none reproduced, each graded
  as a named tolerance in the corpus `loc` comparison rather than matched (the
  each-`as` stale `loc.end` above is one more):
  - **the `_ as ` line swallow** — a newline in the four UTF-16 units before a block
    binding's `:` is overwritten by `read_type_annotation`'s synthetic `_ as `, so the
    annotation's nodes sit that many lines higher;
  - **two line classes** — in a document holding a lone `<CR>`, `<LS>` or `<PS>`,
    acorn-parsed nodes count ECMAScript's terminators where the rest counts `\n` alone
    (graded exactly inside a `<script>`, whose prefix is the document's LF lines, and
    within a band in a template island);
  - **`Program.loc` at the tag** — `read_script` stamps a `<script>`'s `Program.loc`
    at the tag (for its sourcemaps) while `start`/`end` are the content's;
  - **the typed destructure's `loc.end`** at the bracket, above.

  The other direction is a superset: Svelte gives `loc` to acorn-parsed nodes only,
  and tsv gives one to every positioned object (template nodes, `Root`, `<style>`
  and its `content`, `<svelte:options>`, attached comments, every CSS node, and the
  acorn-shaped nodes Svelte builds itself without one — a `{@const}` declaration, the
  `Identifier` of a `bind:` or `class:` shorthand, the `TSTypeAnnotation` of a typed
  `{@const}` or `{#each}` binding, a quoted `<svelte:element this>` literal), where
  there is no oracle to grade it against. The definition itself is graded by
  `tests/loc_definition.rs`.

### Entity Decoding Corrections

Svelte decodes character references with a generated regex over its entity table
(`1-parse/utils/html.js`), and its `validate_code` deliberately answers some codes
differently from [HTML5](https://html.spec.whatwg.org/multipage/parsing.html#character-reference-state).
Those deliberate answers are **matched**, quirks and all — NUL rather than U+FFFD for a
code with no character to emit (a surrogate half, or one past U+10FFFF), and `&#10;`
becoming a space in text (an attribute value keeps the line feed, as the spec does —
[numeric_line_feed](../tests/fixtures/svelte/syntax/entities/numeric_line_feed/)). Four
others are slips in the implementation rather than choices, so tsv follows the spec — the
first three pinned by
[spec_decoding](../tests/fixtures/svelte/syntax/entities/spec_decoding_svelte_divergence/),
whose README carries the per-case argument, the fourth by its own fixture, and every one of
them an upstream candidate:

- **A zero code** — `if (!code) return match` guards the decode against an unknown or
  unparseable reference and catches a code of `0` as the other falsy value, so `&#0;` (any
  spelling) stays literal text. tsv decodes it, to NUL — the sentinel above, rather than the
  spec's U+FFFD, so that a zero code and a surrogate half keep the same answer. The formatter's
  glued-seam respell asks the same decoder, so a zero code split by a hoisted section is
  respelled where Svelte would read the join as it reads the halves
  ([lifted_run_glued_entity_zero_code](../tests/fixtures/svelte/script/ordering/lifted_run_glued_entity_zero_code_svelte_prettier_divergence/)).
- **An omitted plane** — the spec replaces only a surrogate half and a value past U+10FFFF;
  Svelte's `validate_code` enumerates the planes it will emit (0–2, plus two ranges of plane
  14) and drops the rest to NUL, destroying assigned characters — `&#x30000;` is CJK
  Extension G. The enumeration is a slip rather than a policy: plane 14 was *added* by
  [sveltejs/svelte#15823](https://github.com/sveltejs/svelte/pull/15823) after a user hit the
  hole. tsv emits every code point Unicode defines, keeping Svelte's NUL sentinel for the two
  it cannot.
- **The attribute-value boundary** — a semicolon-less reference is held literal only before
  `=` or an ASCII alphanumeric, but Svelte spells the test as JS's `\b(?!=)`, whose word
  class also holds `_` (its own comment beside the regex quotes the spec rule). So
  `<div a="&AMP_">` decodes to `&_` in tsv and stays literal in Svelte. The ASCII half of
  that class is not a divergence — both decoders leave `&AMP中` decoding, since `\b` is
  ASCII-only, and tsv's test is `is_ascii_alphanumeric`, never `char::is_alphanumeric`
  ([attributes/entity_no_semicolon_boundary](../tests/fixtures/svelte/attributes/entity_no_semicolon_boundary/)).
- **A two-code-point reference** — 93 of the 2,231 names in the
  [named character references table](https://html.spec.whatwg.org/entities.json) stand for
  two code points, and Svelte's table (`1-parse/utils/entities.js`) is generated with one
  per name, so the second — a combining mark, a variation selector, or a second character —
  is dropped. A negated relation then decodes to the relation itself: `&NotEqualTilde;`
  loses the combining solidus that negates it, leaving the U+2242 of `&esim;`.
  This is a slip in the generated data rather than a rule, so tsv emits both; the base
  characters, which have their own single-code-point references, are unaffected. Pinned by
  [multi_codepoint](../tests/fixtures/svelte/syntax/entities/multi_codepoint_svelte_divergence/).

### Static Attribute Reader Corrections

A **top-level** `<script>` / `<style>` head is the one place Svelte reads
attributes with `read_static_attribute` rather than `read_attribute`
(`1-parse/state/element.js`): no comments, no whitespace before `=`, no
directives, no `{expr}` — a name run plus a raw value, both taken by regex. tsv
reproduces that reader, including the shapes it admits that the element reader
rejects (`a=<b`, ``a=`b` ``, `a=b'c`, a lone or unbalanced brace in a quoted
value). One case is corrected:

- **Unterminated quoted value** — the value regex's third alternative
  (`[^>\s]+`) matches the run `"b` when neither quoted alternative does, and
  Svelte then decides it was quoted from `raw[0]` alone and strips a character
  off *each* end. `"b`.slice(1, -1) is empty, so `<script a="b>` keeps an empty
  value and the `b` is gone from the AST. The one-sided test is a slip: the
  value never terminated, so any reading loses source, and a formatter matching
  it would print `<script a=""></script>` and discard the author's bytes. tsv
  rejects (`Unterminated string literal in template`). Pinned by
  [static_attribute_unterminated_quote](../tests/fixtures/svelte/script/static_attribute_unterminated_quote_svelte_divergence/);
  the matched half of the reader is
  [static_attribute_grammar](../tests/fixtures/svelte/script/static_attribute_grammar/).

### Block Continuation Clauses

Svelte reads a `{:…}` continuation with one function, `next`
(`1-parse/state/tag.js`), which dispatches on the open block and guards every clause a
block can hold once: `if (block.then) e.block_duplicate_clause(start, '{:then}')`, the
same for `{:catch}`, and the same for `{#if}`'s alternate and `{#each}`'s fallback. A
continuation that would land on a slot already taken is a parse error, so no reading
drops a branch of the author's markup. tsv rejects the same documents — this section is
a **match**, not a correction — and the verdicts are pinned as `input_invalid_*` files:

- `{#if}`: a repeated `{:else}`, and an `{:else if}` following an `{:else}`, beside
  [if/else](../tests/fixtures/svelte/blocks/if/else/);
- `{#each}`: a repeated `{:else}`, beside
  [each/else](../tests/fixtures/svelte/blocks/each/else/);
- `{#await}`: the duplicate `{:then}` / `{:catch}` spellings beside
  [then_catch](../tests/fixtures/svelte/blocks/await/then_catch/),
  [then_shorthand](../tests/fixtures/svelte/blocks/await/then_shorthand/),
  [catch_shorthand](../tests/fixtures/svelte/blocks/await/catch_shorthand/) and
  [then_shorthand_catch](../tests/fixtures/svelte/blocks/await/then_shorthand_catch/).

A continuation that is not the block's own (`{:catch}` after an `{:else}`) takes the
misplaced-continuation error in canonical's wording (`Expected token {:else} or
{:else if}`).

Only the **wording** differs, and it is tsv's own. Canonical reports every one of these
as the named clause appearing more than once. tsv keeps two messages apart: a repeat
(`Duplicate {:else} clause`) and a *different* clause arriving at a slot its predecessor
took (`{:else if} cannot follow {:else}` — that `{:else if}` is the block's first, so
calling it a duplicate would name a clause the author wrote once). `input_invalid_*`
asserts only *that* both parsers reject, so the messages are pinned by
[`tests/svelte_block_continuation_clause.rs`](../tests/svelte_block_continuation_clause.rs)
rather than by the fixtures.

### TypeScript

The TypeScript parser's corrections, the corpus-enforced ones among them, and the TypeScript-mode gating entry are their own catalog: [conformance_svelte_ts.md](./conformance_svelte_ts.md).

### Upstream Fix Candidates

All corrections exist because of upstream bugs. If fixed upstream, tsv would remove the `_svelte_divergence` suffix, delete `expected_ours.json`, and rename `expected_svelte.json` → `expected.json` — or, for a correction reachable only from a form no fixture can hold as `input` ([fixture_overview.md §P4](./fixture_overview.md)), delete the `tests/*.rs` file that pins its trees instead.

This list is the headline set; each entry above names its own **Upstream candidate**.

**acorn-typescript** — fix in acorn-typescript, then Svelte updates its dependency:

- Async generic arrow param decorator — `async <T>(@dec a) => a` accepted, where every other arrow form correctly rejects
- Decorated class modifier line break — `canHaveLeadingDecorator`'s `isDeclareClass` / `isAbstractClass` lookaheads skip line terminators, so `@dec⏎declare⏎class A {}` admits a decorator whose modifier then fails to bind, yielding two overlapping sibling nodes
- `import defer` / `import source` — import-phase declarations not recognized (`Unexpected token` at the phase keyword). tsv parses both; prettier accepts `defer` and rejects `source`, so only the `defer` form has a formatting oracle — [phase_keyword_comment](../tests/fixtures/typescript/modules/imports/phase_keyword_comment_svelte_prettier_divergence/)
- `const` type params — `const` modifier on interface / type-alias type params (a **class** type param takes it)
- Import type options — `import()` type assertion options
- Anonymous class-expression `id` — omitted for implements-first heritage
- `export default class implements I {}` — anonymous default class with implements-first heritage rejected (`implements` read as a reserved-word name)
- `export default abstract class {}` — anonymous abstract default class rejected: `parseExportDefaultDeclaration`'s `isAbstractClass` arm calls `parseClass(cls, true)`, demanding a name, where acorn's default-export path passes `"nullableID"`
- Type assertion vs. generic arrow — `<T>` before any arrow (even a parenthesized one) reads as type parameters; the parenthesized-arrow abort check is dead code
- Negative literal type before postfix brackets — `tsParseNonArrayType`'s `-` arm reads the literal with `parseMaybeUnary`, so `-1[]` is rejected at the `]` and `-1[K]` becomes the literal type `-(1[K])` where tsc reads an array type and an indexed access
- Arrow return type in a conditional's consequent — `shouldParseArrow`'s return-type `tryParse` keeps `(b): c => d` in `a ? (b) : c => d`, then fails on the missing ternary `:`
- Class-member `static` line break — `parseClassElement` folds `static` into the `tsParseModifiers` loop, whose uniform `tsTokenCanFollowModifier` → `!hasPrecedingLineBreak()` guard imposes a restriction ecma262's `ClassElement` does not have, so `class C { static⏎c = 3 }` ASI-splits into two members where tsc, prettier and plain acorn all read one static field. The `parseClassElement` it overrides already reads it right
- `export default abstract` line break — `isAbstractClass`'s `this.lookahead().type === tt._class` omits the line-break test tsc's `nextTokenIsClassKeywordOnSameLine` makes, so `export default abstract⏎class Base {}` welds into one exported abstract class and the line terminator vanishes; its `async` neighbour in the same `parseExportDefaultDeclaration` already honours the restriction
- Decorated `export default` value with `abstract` — `parseExportDefaultDeclaration` asks `isAbstractClass` only at the value's first token, and a value led by `@` goes to the expression parser, whose decorated class takes no modifier, so `export default @dec abstract class Foo {}` fails where tsc reads a class declaration carrying `abstract`
- A `<<` after a `typeof` query — inside a type `<<` reads as two `<` tokens, so `tsParseTypeQuery` opens a type-argument list at it and `a as typeof b << c` fails where tsc's `tryParseTypeArguments` (a lone `<` only) leaves the shift

**acorn core** — fix in acorn, then acorn-typescript and Svelte pick it up:

- Hashbang ahead of a `"use strict"` prologue — `strictDirective`'s raw-source pre-scan steps over whitespace and comments but not the `#!` line, so the directive goes unseen and a legacy octal behind it parses as sloppy; it could skip a leading hashbang the way `skipSpace` does — [script_goal/hashbang_directive_octal](../tests/fixtures/typescript/script_goal/hashbang_directive_octal_svelte_divergence/)

(The `v`-flag regex is not an **acorn core** candidate: acorn supports the `v` flag and its
set operations, and correctly rejects the one construct
[unicode_sets_advanced](../tests/fixtures/typescript/expressions/literals/regex/unicode_sets_advanced_svelte_divergence/)
exercises — `/[a-z--[aeiou]]/v` is invalid ECMAScript, which V8 throws on too. That fixture is not
an upstream bug at all; it is tsv deferring the `IsValidRegularExpressionLiteral` early error
because regex bodies are opaque, so it does not meet this section's bar and will become an
`input_invalid_*` fixture when the diagnostics layer lands.)

**Svelte CSS parser** — fix directly in Svelte:

- Forgiving :is()/:where() — Strict parsing where spec requires forgiving
- :nth-child(An+B of S) — Incorrect AST structure for `of S` syntax
- Attribute namespaces — `[ns\|attr]` not supported
- No-namespace selectors — `\|element` not supported
- Empty-after-comment decl — Rejects `prop: /* c */;` after stripping comments — Prettier still formats it
- Block-valued custom properties — Rejects `--x: { … }` (`css_expected_identifier`) — Prettier still formats it
- Stray `;;` garbage declaration — `border-box;;` yields `{property: ";"}` swallowing the next declaration (spec: drop empty declarations)
- Comment-touching-property garbage — `color/* c */:` yields `property: "color/*"` (`read_until` scans to the whitespace inside the comment)

**Svelte template parser** — fix directly in Svelte:

- `using` / `await using` — Explicit Resource Management declarations rejected: Svelte parses with `ecmaVersion: 16`, and the acorn it ships reads them only at a later edition
- each-`as` stale `loc.end` — TS-mode as-expression unwrap patches the expression's `end` offset but not `loc.end`
- Block-annotation `?:` rewrite — `read_type_annotation`'s `.replace(/\?\s*:/g, ':')` edits the string acorn measures positions in, so an optional member in a block binding's `: T` loses `optional` and shifts every later offset one byte short (see [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections))
- Block-annotation expression tail — `read_type_annotation` parses the annotation as the tail of a synthetic `_ as` *expression*, so an `as` / `satisfies` chain keeps only its last type, any other operator tail leaves the annotation with no type at all, and in `{#each}` an operator tail swallows the `(key)` as a call. It should read a type (see [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections))
- Manufactured-line comment dedent — `onComment` measures a multi-line block comment's indentation in the string the reader handed acorn (a blanked `<script>` prefix, an annotation's `_ as ` over a swallowed newline), so on the line a manufacture ends the `value` is dedented by a run the document does not hold. It should read the document's line (see §Comment Attachment Differences)

### Comment Attachment Differences

**Svelte's comment glue duplicates or drops comments at `<script>` and template boundaries**, and tsv attaches each comment once, in its source region; one further entry, the last, follows from tsv's own key order (§Key Order) instead. In every case below the distinct-comment set is identical (the comment is preserved on its source node and/or in the root `comments` array), `ast_diff` confirms semantic equivalence, and the formatter — which locates comments by position — is unaffected.

- **Module-script comment duplicated onto the instance script.** Svelte parses the `<script module>` and instance `<script>` against one shared `root.comments` array, and the instance parse's `add_comments` walk is not given a fresh queue, so every module-script comment (leading *or* trailing) is also shifted into the instance script's first statement (`instance.content.body[0].leadingComments`) — or, when the instance script holds no statement at all, into the Program's own `trailingComments` (the walk's root special case, which takes every leftover comment). Either way the copies form a **prefix** of the array, ahead of the instance's own comments in source order, so each of the instance's own comments reads one whole prefix later than tsv lists it (the corpus matcher `svelte_instance_comment_duplication` admits exactly that shift and nothing else). tsv keeps each module comment only on the module body.
  - [module_comment_instance_duplication_svelte_divergence](../tests/fixtures/svelte/script/module_comment_instance_duplication_svelte_divergence/) — the first-statement shape
  - [module_comment_empty_instance_duplication_svelte_divergence](../tests/fixtures/svelte/script/module_comment_empty_instance_duplication_svelte_divergence/) — the statement-less shape: the module comment lands at `trailingComments[0]` and the instance's own two comments at `[1]` and `[2]`

- **No-`as` `{#each}` head duplicates a key-paren comment.** With no `as` binding (`{#each items, i (key)}`), canonical reads the head twice: `read_expression` first parses `items, i (key)` as one sequence expression — collecting the key's comments — and the `{#each}` reader then keeps only the first operand and rewinds `parser.index` to the iterable's end so the `, index (key)` tail can be read properly, whose own `read_expression` collects the same comments again. Both copies land in the shared `root.comments` and both attach to the key node. tsv reads the tail once, so each comment is listed once and attached once. The `as`-bound shape (`{#each items as item, i (key)}`) is read once by both and matches. Also a `_prettier_divergence` (prettier drops a comment trailing the key) — see [conformance_prettier_svelte.md §Svelte: Attributes](./conformance_prettier_svelte.md#svelte-attributes).
  - [each/no_as_key_comment_svelte_prettier_divergence](../tests/fixtures/svelte/blocks/each/no_as_key_comment_svelte_prettier_divergence/)

- **TypeScript `{#each}` head drops its expression's leading-comment attachment.** Under `lang="ts"` acorn-typescript reads even a bare `items as item` head as a `TSAsExpression`, so **every** TS each head — assertion or not — takes canonical's type-assertion unwind, which rebuilds the expression from the node acorn produced and discards the `leadingComments` attached to the node it drops. Whether the attachment survives is then incidental to the authored line layout: a same-line comment loses it, one on its own line keeps it. tsv attaches it to the surviving node in every case, the same verdict as the `remove_parens` loss below; a non-TS component takes no unwind and both parsers attach ([syntax/comments/expr_block_each](../tests/fixtures/svelte/syntax/comments/expr_block_each/)). Also a `_prettier_divergence` — see [conformance_prettier_svelte.md §Svelte: each-head comments under `lang="ts"`](./conformance_prettier_svelte.md#svelte-each-head-comments-under-langts).
  - [each/type_assertion_comment_svelte_prettier_divergence](../tests/fixtures/svelte/blocks/each/type_assertion_comment_svelte_prettier_divergence/)
  - **The same unwind's other consequence: it DUPLICATES what the discarded parse scanned.** Its `onComment` has already pushed into the shared `root.comments` before the node is thrown away, and the re-read after the rewind pushes the same comments again; `add_comments` re-filters the whole accumulated array, so both copies attach too. The trigger is how far that speculative parse reached, not where the comment sits: a comment **inside the binding pattern** always doubles (the pattern *is* the `as` type it read), while one **inside the key parens** doubles only with a `, index` ahead of it (the comma makes the parse a sequence expression that runs on through the key) — with no index the same comment is listed once. The reader's other retry doubles comments too: where the whole-head parse THROWS — a binding pattern holding a default reads as no expression (`{#each xs as A[] as { a = 1 }}`) — canonical truncates the head at the `as` before the failure and parses again, so every comment the failed parse scanned ahead of that point is listed twice (`{#each xs /* c */ as A[] as { a = 1 }}`, and in a head whose expression goes on past the assertion, `{#each xs as A[] /* c */ ?? [] as { a = 1 }}`). tsv answers the `as` question with read-only probes (`tsv_ts::__private::TopLevelAs` and the separator walk's type and expression extents) that register nothing, so there is no discarded parse and each comment exists once. Same mechanism as the no-`as` head above, which needs no `lang="ts"` to reach it.
    - [each/ts_head_comment_duplication_svelte_prettier_divergence](../tests/fixtures/svelte/blocks/each/ts_head_comment_duplication_svelte_prettier_divergence/) — both triggers plus both null controls (the index-less key, and an `{#if}` head, which takes no unwind)

- **A comment trailing an operator iterable, ahead of the binding's `as`, attaches to the operator's right operand.** Under `lang="ts"` canonical parses the whole head as one expression, the binding's `as` included, and `as` binds tighter than a logical, conditional or other looser operator: `{#each a ?? b /* c */ as item}` is `a ?? (b /* c */ as item)` to acorn-typescript, whose comment walk gives the comment to the assertion's operand, `b`. The unwind replaces the assertion with that operand and keeps the attachment, so canonical's iterable carries the comment on `right.trailingComments`. tsv reads the iterable up to the separator and attaches the comment to the node it trails there, the whole iterable. A head whose expression goes on past an assertion reads the same way (`{#each xs as A[] ?? [] /* c */ as item}`). Where the operator binds tighter than `as` (`a + b /* c */ as item`) the assertion's operand is the whole iterable to canonical too, and both attach it there.
  - [each/operator_iterable_trailing_comment_svelte_prettier_divergence](../tests/fixtures/svelte/blocks/each/operator_iterable_trailing_comment_svelte_prettier_divergence/) — a logical iterable and one behind an assertion, plus the `+` null control

- **`{@const}` with a type annotation duplicates every comment from the `:` to the tag close.** Svelte's `read_type_annotation` tricks acorn into parsing the annotation by building `_ as <annotation> = <init>`; that parse is an `AssignmentExpression`, so the reader's own "gets mangled — fix it" branch **re-parses** the slice up to the `=`. The first parse is discarded, but its `onComment` has already pushed everything it scanned into the shared `root.comments`, and the two real parses then push their own copies — order [pass 1: all, pass 2: annotation region, pass 3: init region]. `add_comments` re-filters the *whole accumulated* array rather than its own parse's pushes, so the duplicates are attached as well. The trigger is the annotation's **presence**, not a comment's position: an *init* comment is doubled too when the binding carries an annotation, and listed once when it does not. tsv parses the annotation as part of the binding, once, so each comment exists once and attaches once; the formatter matches prettier on every shape. At corpus scale the copies are admitted by the matcher `comment_dedup` only as copies — an array longer on the canonical side by exactly its repeated spans, a root `comments[i]` that is tsv's i-th distinct comment — so a comment tsv drops is never read as one.
  - **The two copies need not land on the same NODE, so the duplication can be an attachment tsv has nowhere.** `add_comments` walks with the whole accumulated array as its queue, so at a **union seam** the copies split rather than stacking: `{@const a: A /* c */ | B = expr}` gives `A` a `trailingComments` (the gap to the comment is acorn's own `/^[,) \t]*$/`) and then `B` a `leadingComments`, where a comment leading the whole type gives one node `[c, c]`. The seam is not what produces it — the same comment at the same seam in a plain `<script>` (`let a: A /* c */ | B;`), which Svelte reads once, is attached to `A` alone by **both** parsers, which is tsv's answer inside the tag too.
  - **The two copies of a multi-line block comment can also carry two different `value`s.** acorn's `onComment` dedents such a comment by the `[ \t]` run opening its line **in the string acorn was handed**, and the discarded parse was handed a different one from the surviving parse (the discarded pass reads the `_ as ` manufactured source, where a newline swallowed before the colon joins the colon's line onto the binding's; the surviving init parse reads the raw template). So the duplication is not always a duplicate: `[pass 1: all]` can list an *init* comment dedented against the binding's line and `[pass 3: init region]` the same comment dedented against its own (`\t{@const a⏎\t\t: T = /* i⏎\t\t j */ e}` — Svelte `[" i\n\t j ", " i\n j "]`). tsv emits one value, measured on the document's line — for an init comment, the copy the surviving init parse made, since that parse read the raw template. A comment inside the annotation itself is the manufactured-line dedent divergence below.
  - [const_annotation_comment_svelte_divergence](../tests/fixtures/svelte/tags/const/const_annotation_comment_svelte_divergence/)

- **A multi-line block comment opening on a manufactured line is dedented by the document's line, not by the string acorn was handed.** acorn's `onComment` (`1-parse/acorn.js`) dedents a multi-line block comment: it takes the `[ \t]` run opening the comment's line and strips one copy of it from the start of every line of the `value`. The dedent itself is deliberate — esrap prints `value` back — and tsv keeps it, with Svelte's own two line-terminator classes (a `\n`-only walk-back to the line start, an `m`-mode `^` strip; pinned by [comment_dedent_line_terminators.rs](../tests/comment_dedent_line_terminators.rs)). What it measures is the accident: Svelte reads the run **in the string its reader handed acorn**, and two readers hand acorn one the document does not hold — `read_script` blanks everything ahead of a `<script>` body with `replace(/[^\n]/g, ' ')`, and `read_type_annotation` writes `_ as ` over the five UTF-16 code units ending at a block binding's colon, swallowing any `\n` among them. On the one line where that manufacture ends, Svelte therefore dedents by a run the document does not hold. It goes three ways: an indented `<script>` tag's tab reads to Svelte as a blanked space, so the tab survives into its `value` where tsv strips it (`\t<script>/* a⏎\t b */` — Svelte `" a\n\t b "`, tsv `" a\n b "`); a column-0 `<script>`'s eight blanked columns strip eight spaces the author typed where the document's line opens with no run at all (`<script>/*⏎        c */` — Svelte `"\nc "`, tsv `"\n        c "`); and a swallowed newline joins the colon's line onto the binding's, so Svelte measures the BINDING line's run and the two differ whenever those lines are not indented alike (`\t{#each xs as x⏎\t\t: /* a⏎\t\t b */ T}` — Svelte `" a\n\t b "`, tsv `" a\n b "`). The run is an artifact of how each reader built acorn's input, and reproducing it meant modeling that string — the blanking in JS's units (one space per UTF-16 code unit), the swallowed newline. tsv measures the run on the **document's** line — the same walk-back and the same `[ \t]` class over the author's bytes — so the comment's `value` is the one it gets on every other line, where the two parsers agree. The comments and their spans are the same in both; only the `value` differs, and the formatter, which reads the source, is unaffected. Reach is small: both formatters move these heads (a script's first statement below its tag, an annotation head joined back onto one line), so the trigger survives only in unformatted code. Graded at corpus scale by the `corpus:compare:parse` matcher `manufactured_line_comment_dedent`, which admits a `value` difference only when ours is exactly the document-line dedent of the comment's own text, canonical's is a uniform `[ \t]` dedent of the same text (or none), and the comment opens on a line holding a `<script>` tag or a binding / snippet head.
  - Neither spelling can be a fixture — prettier reformats a script body through an ignore directive, both formatters put its first statement below the tag, and both join the annotation head — so the divergence is pinned by [comment_dedent_document_line.rs](../tests/comment_dedent_document_line.rs), each row beside the value the oracle gives
  - The readers that hand acorn the template itself are the **matched** half — a destructuring binding, a `{#snippet}` head, an annotation whose `_ as ` swallows no newline — pinned against the oracle, behind `<!-- prettier-ignore -->`, by [syntax/comments/head_multiline_comment_dedent](../tests/fixtures/svelte/syntax/comments/head_multiline_comment_dedent/)

- **Leading HTML comment duplicated onto every later lifted root.** A leading fragment HTML comment (`<!-- @component … -->`) before a `<script module>` + instance `<script>` pair is attached to *both* the module Program and the instance Program. tsv attaches it once, to the nearest (module) script Program; the comment is also a `Comment` node in the fragment in both parsers, so nothing is lost. The mechanism is that a lifted `<script>` / `<style>` is never appended to the fragment, so canonical's backwards walk (`1-parse/state/element.js`) steps over one as if it were absent — which means a **`<style>` is a second root too**, in both directions: `<!-- c --><script/><style/>` gives canonical the comment on the instance *and* on the stylesheet, and `<!-- c --><style/><script/>` likewise. tsv stops the walk at the hole the lifted tag leaves between two fragment nodes, so the nearest root keeps it in every arrangement. (With a single lifted root there is nothing to copy onto and tsv matches Svelte.) The corpus matcher `svelte_lifted_root_comment_duplication` replays canonical's walk from the root carrying the copy — back over whitespace-only text and the other lifted roots' spans to the `Comment` it copies — and admits the copy only when that walk stepped over at least one other root, so the nearest root's copy, the one tsv owes, is never excused, not even by an earlier comment with the same text. The three arrangements are pinned as controls in [svelte_preceding_comment.rs](../tests/svelte_preceding_comment.rs), which also pins the gap-class rule this stance shares a reader with.
  - [leading_html_comment_instance_duplication_svelte_divergence](../tests/fixtures/svelte/script/leading_html_comment_instance_duplication_svelte_divergence/)
  - [ordering/ignore_directive_section_scope_svelte_divergence](../tests/fixtures/svelte/script/ordering/ignore_directive_section_scope_svelte_divergence/) — the same shape with the comment a `prettier-ignore` directive, pinning its formatter side: the directive freezes the module script alone

- **A leading comment on an EMPTY container collects every comment after it.** `add_comments` assigns `node.leadingComments` *before* it recurses, so zimmerframe's `next()` (`for (const key in node)`) finds that freshly-added array among the node's own keys — and its entries carry a `type` (`'Block'` / `'Line'`), which is all zimmerframe asks. **Each leading comment is therefore walked as an AST node**, with the node it leads as its parent. That is inert until the parent is one of the four containers whose `is_last_in_body` test is `parent.body.indexOf(node) === parent.body.length - 1`: a comment object is never *in* `body`, so `indexOf` is `-1`, which equals `length - 1` exactly when the container is **empty**. The comment then reports itself last-in-body and drains every remaining comment up to the container's `end` into its own `trailingComments` — a `trailingComments` array nested *inside* a `leadingComments` entry. tsv attaches comments to wire nodes only, so a comment never becomes a walk node and never claims another; the drained comments land where the walk puts them without it. Nothing is lost either way — every comment is in the root `comments` array in both parsers. Empty `ArrayExpression` / `BlockStatement` / `ObjectExpression` all reach it, in `<script>` and in template islands alike. A trailing `else {}` whose body is a lone comment, after an `else if` whose body is one too (`else if (b) { // r⏎} else { // s⏎}`), is the same trigger in real code: `// r` leads the empty `else` block and drains `// s`, which tsv attaches where Svelte's walk would without the drain — trailing the `if`, or leading the statement after it when one follows. The corpus matcher `svelte_empty_container_comment_drain` admits canonical's nested array only under an empty draining container, and tsv's attachment of the drained comments only when canonical holds every one of them in such an array and only where that walk can put them (trailing the container or an ancestor of it, or leading the first node after it), so a comment tsv attaches anywhere else stays undocumented.
  - [empty_container_leading_comment_svelte_divergence](../tests/fixtures/svelte/syntax/comments/empty_container_leading_comment_svelte_divergence/) — the array and block spellings, plus a **non-empty** container as the null control (the object spelling has the identical trigger and is left out only because `{ /* c */ }` also carries the separate [§Empty-object comment bracket spacing](./conformance_prettier_ts.md#typescript) formatting divergence)

- **Template-expression comment at a bare grouping paren inside an expression.** Svelte's `parse_expression_at` sets acorn's `preserveParens: true`, so every grouping pair is a `ParenthesizedExpression` node of the comment walk — a comment before its `(` leads it, a last-in-body pair takes the comments trailing it, and its inner node sees the pair's `)` as the parent's end — and Svelte's subsequent `remove_parens` discards each pair together with every comment it claimed, leaving those only in the root `comments` array. tsv models the pairs it has a span for, and matches Svelte at each: a **JSDoc cast**'s parens and the pair a glued block keeps when its interior opens with a `//` (`{b ??⏎/* c */ (⏎// d⏎a)}`; both are `ast::CommentBoundPair`'s span) run as a silent node of the attach walk, claiming as the pair would and emitting nothing, and the bare pairs around an island's **root** are read back off the source around it and run the same way, below the root — as are the pairs around each element of a multi-identifier `{@debug}` list, whose one parse's discarded `SequenceExpression` holds those pairs as its elements and so spans the first element's `(` to the last element's `)` (pinned in [svelte_paren_root_trailing_comment_attach.rs](../tests/svelte_paren_root_trailing_comment_attach.rs)). A bare pair **inside** the expression keeps no span in tsv's tree, so a comment that pair would have taken lands on the inner expression instead — `{f(/* c */ (a))}` attaches `c` to `a`, where canonical attaches it nowhere, and `{[(a) /* c */ /* d */]}` gives `a` both trailing comments where canonical's last-in-body pair takes `d`. This is template-only — a plain `<script>` parse does not set `preserveParens`, so the same comment attaches in both parsers there. The corpus matcher `svelte_template_paren_comment` admits a template `leadingComments` Svelte lacks only when the node's first preceding token is a `(`, the comments tsv attached are the run directly ahead of it (nothing but whitespace and comments between, so a call's `(` after its callee is refused), and canonical attached none of them anywhere.
  - [template_expr_paren_comment_svelte_divergence](../tests/fixtures/svelte/syntax/comments/template_expr_paren_comment_svelte_divergence/) — precedence parens, isolating the parser difference
  - **The pairs tsv models are matches**, at every position a template expression takes — the cast's own `@type` comment leads the discarded pair and attaches nowhere on either side, and a comment trailing a parenthesized island root attaches as acorn's per-node rule gives it to the inner node (the first comment of a same-line run, through the `)` in the `/^[,) \t]*$/` gap class), the rest of the run going to the discarded root through the fallback. Pinned by [template_expr_paren_trailing_comment](../tests/fixtures/svelte/syntax/comments/template_expr_paren_trailing_comment_prettier_divergence/) (both comments at every cast-root position; the bare-root and newline-separated spellings no formatter leaves standing are in [svelte_paren_root_trailing_comment_attach.rs](../tests/svelte_paren_root_trailing_comment_attach.rs)), [jsdoc_cast_template](../tests/fixtures/svelte/syntax/comments/jsdoc_cast_template_prettier_divergence/), [each/destructure_computed_key_jsdoc_cast](../tests/fixtures/svelte/blocks/each/destructure_computed_key_jsdoc_cast_prettier_divergence/) (a binding pattern's computed key), [tags/const_jsdoc_cast_own_line](../tests/fixtures/svelte/tags/const_jsdoc_cast_own_line/), [tags/render_jsdoc_cast_root](../tests/fixtures/svelte/tags/render_jsdoc_cast_root_prettier_divergence/), [tags/debug/debug_jsdoc_cast](../tests/fixtures/svelte/tags/debug/debug_jsdoc_cast_prettier_divergence/), the braced-head cast-reflow family ([blocks/head_jsdoc_cast_own_line](../tests/fixtures/svelte/blocks/head_jsdoc_cast_own_line_prettier_divergence/) and its siblings, [conformance_prettier_svelte.md §Svelte: Own-line JSDoc cast at a braced head](./conformance_prettier_svelte.md#svelte-own-line-jsdoc-cast-at-a-braced-head)), and [tags/assignment_prettier_ignore_head](../tests/fixtures/svelte/tags/assignment_prettier_ignore_head_prettier_divergence/) (a directive leading a bare root pair — tsv's own canonical output for a frozen assignment head).
  - **A `{#snippet}` parameter list keeps its pairs** — its reader skips `remove_parens`, so the wire holds every bare pair as a `ParenthesizedExpression` (tsv's `preserve_parens` sub-parse emits them too), and none of this entry applies there. A JSDoc cast's pair is one of them: the wire keeps its `ParenthesizedExpression`, the cast's comment leading it, in both parsers — pinned by [blocks/snippet/param_default_jsdoc_cast](../tests/fixtures/svelte/blocks/snippet/param_default_jsdoc_cast/).

- **An `async <T>(…)` arrow's head comments attach in the arrow's one key order.** tsv's wire gives every node type one key order (§Key Order), and `ArrowFunctionExpression`'s is the order acorn-typescript writes on its common routes (`parseParenArrowList`, `parseSubscriptAsyncArrow`, the `<T>(…) => …` graft): `returnType` first, then `id` … `params`, `body`, and `typeParameters` last. The generic async route (`tsTryParseGenericAsyncArrowFunction`, `async <T>(…) => …`) is the one that writes `typeParameters`, `params`, `returnType` first. Svelte's `add_comments` walks keys in order and gives a node every queued comment that starts before it, so on that route alone the head's comments land on different nodes: with a return type, every comment ahead of it in the head leads the return type under tsv (`async <T>(x /* c */): T => x` — Svelte `x`'s `trailingComments`, tsv the `TSTypeAnnotation`'s `leadingComments`), as acorn's own order does on the common route; without one, every comment in the head ahead of the parameters — before or inside the type parameters — leads the first parameter, or the body when there is none (`async /* c */ <T>(x) => x` — Svelte the `TSTypeParameterDeclaration`, tsv `x`; `async </* c */ T>() => x` — Svelte `T`, tsv the body `x`). Every comment stays on a node of the same arrow and in the root `comments` array, and the formatter, which locates comments by position, is unaffected. Svelte's analyze phase does read `leadingComments` (a `svelte-ignore` scopes to the node it leads), so on this route a moved comment can carry a `svelte-ignore` onto or off a JS node; the compiled JS output is unaffected, since the printer places comments by position. The corpus matcher `generic_async_arrow_comment_order` admits a comment-array difference only on the type parameters, a parameter, the return type or the body itself (never a node inside it) of a canonical async arrow whose type parameters follow `async`, and only for comments between the arrow's start and its body.
  - [async_generic/params_comment_return_type_svelte_divergence](../tests/fixtures/typescript/expressions/arrow/async_generic/params_comment_return_type_svelte_divergence/) — with a return type, three comments moving and one control inside the return type; without one, `e`, `f`, `g` — a comment before or inside the type parameters moving to the first parameter or the body
  - [async_before_params_comment_svelte_prettier_divergence](../tests/fixtures/typescript/expressions/arrow/async_before_params_comment_svelte_prettier_divergence/) — without one, the comment between `async` and `<T>`; also a `_prettier_divergence` — see [conformance_prettier_ts_comments.md §Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation)

### Known Acorn-TypeScript Bugs (Not Corrections)

These are bugs in **upstream/standalone `acorn-typescript`** — the non-fork npm
package, distinct from the `@sveltejs/acorn-typescript` fork this project
pins (`crates/tsv_debug/sidecar/package.json`) and that every other
"acorn-typescript" mention in this doc refers to. They **don't affect Svelte
users** (Svelte's fork handles them):

**Abstract methods break namespace export scope tracking** (upstream `acorn-typescript`, reported at 1.4.13): Abstract methods inside abstract classes corrupt the module scope, causing subsequent namespace imports to fail. Raw `.ts` parsing fails but `.svelte` files work fine. No fixture needed.

---

## Compile Neutrality

Every divergence above that Svelte's compiler can see is claimed **compile-neutral**: the tree tsv emits, turned into Svelte's internal AST, compiles to the same JS and CSS as Svelte's own parse. `npm run compile:via-tsv` holds the claim — Svelte's own compiler, stock and with tsv's parse swapped in, over the compile fixtures and the real-code snapshot ([compile_tooling.md §Parse-Swap Check](./compile_tooling.md#parse-swap-check-compilevia-tsv)) — and a divergence that moves compiled code is a bug in tsv or in this claim. What the claim rests on:

- **Key order** (§Key Order) — the compiler's visitors walk child-bearing keys, whose relative order tsv keeps; scalar order is invisible to it.
- **`Nth.selector`** (§CSS Corrections) — scoping and pruning read the selector either way, so the compiled CSS is the same.
- **The one import/export shape** (§Module dialect) — the compiler asks only whether a kind is `"type"`, and esrap prints either spelling.
- **Comments attached once** (§Comment Attachment Differences) — the module-script comments Svelte copies onto the instance script reach no output; a comment esrap prints, it prints once either way.
- **Plain objects** — tsv's JS nodes are plain objects rather than acorn's `Node` / `SourceLocation` instances; the compiler reads fields, never classes.

One divergence moves output, and only comment position: tsv's `loc` on a node Svelte builds without one (the shorthand `Identifier` above). esrap flushes pending comments before the next node that carries a `loc`, so a comment the server output orphans (one inside a dropped `$effect`) prints at that node rather than at the next one Svelte positioned — the code identical, graded `cosmetic` by the check.

## Compat Behaviors

Implementation oddities in Svelte's parser that tsv replicates for AST compatibility. These are NOT in divergence directories—tsv matches Svelte exactly.

### CSS Compat Behaviors

- Backslash doubling in values — raw source extraction in `crates/tsv_css/src/ast/convert/mod.rs`
- Unicode escape first-digit duplication — raw source extraction in `crates/tsv_css/src/ast/convert/mod.rs`
- Comment-before-colon in declaration value — `crates/tsv_css/src/ast/convert/mod.rs`
- Block-comment stripping in declaration value — `strip_css_comments` in `crates/tsv_css/src/ast/convert/mod.rs`
- Block-comment stripping in at-rule prelude — `strip_css_comments` in `crates/tsv_css/src/ast/convert/mod.rs`
- :dir()/:lang()/::highlight() identifier wrapping — `classify_pseudo_args` in `crates/tsv_css/src/parser/pseudo.rs`
- ::part() ident run re-projected onto parseCss's selector-list arg shape — `write_part_args` in `crates/tsv_css/src/ast/convert/write.rs` (the projection synthesizes descendant-combinator `TypeSelector` chains only, which is what binds it to the parser's ident-run model — see [§CSS Parser Scope & Error Model](#css-parser-scope--error-model))
- Selector-name half-decoding (class/id/type, pseudo-class/element, **and** attribute names) — `raw_selector_name` in `crates/tsv_css/src/ast/convert/mod.rs`
- HTML comment (CDO/CDC) `<!-- ... -->` swallow at statement/selector-list boundaries — `skip_html_comment_markers` in `crates/tsv_css/src/parser/mod.rs`

Backslash doubling and unicode-escape duplication are inherited "for free" by extracting raw bytes (`source[span]`) into the public JSON value — Svelte's parser embeds those quirks in its span, so reproducing the bytes reproduces the quirks. No quirk-specific encoder runs.

**Selector-name half-decoding.** Svelte's `read_identifier` decodes a selector name only *half*-way: a **hex** escape (`\3A `, `\1F600`, with an optional single-whitespace terminator) decodes to its codepoint, but an **identity** escape (a backslash before a non-hex char — `\?`, `\@`, `:f\oo`) keeps the backslash. tsv's internal lexer fully decodes (the spec-canonical `<ident-token>` value, e.g. `:f\oo` → `foo`), so the public `name` is reconstructed half-decoded from the raw span by `raw_selector_name` for **every** selector kind — class/id/type, pseudo-class/element, and attribute. (For class/id/type and pseudo names the formatter already emitted the raw source from the span, so formatting was unaffected; **attribute** names additionally needed the formatter fixed — it had reconstructed the selector from the *decoded* `name`, so `[f\oo]` printed as `[foo]` and even `[\41 b]` as `[Ab]`, silently dropping escapes. The internal `Attribute` selector carries a `name_span` (the name token within `[ns|name op 'value' flags]`); the printer emits it raw and convert half-decodes it, so escapes are preserved in output and the AST matches Svelte.) **Why match the half-form and not the spec:** the public AST's contract is value-for-value parity with Svelte's `parseCss` (tsv is a drop-in for it), so where Svelte's scan-based decode diverges from the CSS Syntax spec's full ident decode, tsv mirrors Svelte. Pinned by [css/selectors/escaped_names](../tests/fixtures/css/selectors/escaped_names/) (class/id/type identity escapes), [css/selectors/pseudo_escaped_identity](../tests/fixtures/css/selectors/pseudo_escaped_identity/) (pseudo identity escapes — `:f\oo` → `"f\\oo"`, never `"foo"`), and [css/selectors/attribute/escaped_identity](../tests/fixtures/css/selectors/attribute/escaped_identity/) (attribute names — both the AST half-decode and the formatter preserving the raw escape).

**Block-comment stripping**: the public `Declaration.value` and `Atrule.prelude` strings have `/* … */` comments removed in place (surrounding whitespace preserved) and the result trimmed. tsv applies this in `strip_css_comments` at the conversion boundary; the helper is string- and `url()`-aware so `/*` sequences inside `"…"`, `'…'`, or `url(…)` are kept verbatim.

**HTML comment (CDO/CDC) swallow.** The legacy `<!-- … -->` markers (CSS Syntax's CDO/CDC tokens, from the old `<style><!-- … --></style>` browser-hiding idiom) are read by Svelte's `parseCss` as a *comment span* at its `allow_comment_or_whitespace` boundaries — the stylesheet/block body (`read_body`) and the selector-list start / after a complete selector / after a comma (`read_selector_list`). It reads to the required `-->` and **discards everything between**, emitting no node. This departs from CSS Syntax 3, where `<!--` (CDO) and `-->` (CDC) are two *independent* no-op tokens and the content between them parses as ordinary CSS: per spec `<style><!-- h1 { color: red } --></style>` keeps the `h1` rule, but `parseCss` (and thus tsv) drops it, and the whole-stylesheet idiom `<!-- …rules… -->` parses to an **empty** stylesheet (so `format` deletes the wrapped CSS — matching Svelte's compiled output, where the rules are already dead). tsv matches `parseCss` via `skip_html_comment_markers` (`crates/tsv_css/src/parser/mod.rs`): the boundary skip discards the span (unterminated `-->` is an error, mirroring Svelte's `eat('-->', true)`); in **value** and **at-rule-prelude** position the markers are NOT special (those readers scan raw, so a `;`/`{` between them stays significant), and `<!--` between compounds (`h1 <!-- --> p`) is rejected — all matching `parseCss`. Pinned by [tests/css_cdo_cdc.rs](../tests/css_cdo_cdc.rs) and the svelte-fixtures gate (`css/samples/comment-html`); the formatter drop-on-format and prettier's invalid-CSS mangling are the `_prettier_divergence` at [css/tokens/html_comment_prettier_divergence](../tests/fixtures/css/tokens/html_comment_prettier_divergence/), cataloged in [conformance_prettier_css.md §CSS: HTML comments (CDO/CDC)](conformance_prettier_css.md#css-html-comments-cdocdc). **Residual** (a near-term, non-fixtured limit): a marker at the *start* of a **pseudo-argument** selector list — `:has(<!-- --> > img)` (rejects), `:is(<!-- --> .a)` (accepts, but with a divergent `Invalid`-selector shape) — and a marker interleaved with a `/* */` comment at a selector boundary are not matched. Both are deeply pathological (a legacy HTML comment inside a `:has()`/`:is()` argument) and reach neither the gate nor the corpus; normal rule selector lists match exactly.

### TypeScript Compat Behaviors

- Radix-literal digit-fold accumulation — `parse_radix_f64` in
  `crates/tsv_ts/src/parser/scan.rs` mirrors acorn's `readInt`
  (`total = total * radix + val` in doubles), which past 2^53 can land one
  ulp below the correctly rounded value (V8/`parseInt` round exactly; acorn
  doesn't). Matching acorn is the conformance target — don't "fix" with a
  u128 cast. Pinned by
  [literals/numeric/edge_cases](../tests/fixtures/typescript/expressions/literals/numeric/edge_cases/)
  (`hexBeyondSafe`/`octBeyondSafe`).
- One `loc` line rule per document: ECMAScript's terminators for a TypeScript
  document (acorn's, applied even inside string literals) and `\n` alone for a
  Svelte document — every island in it included — so the same script content
  reports different lines as a `.ts` file and inside `<script>` when it holds a
  lone `<CR>` / `<LS>` / `<PS>`. Svelte's own wire mixes the two classes inside one
  document; tsv's does not (see §Svelte Template Corrections). Pinned by
  [syntax/unicode_line_terminators](../tests/fixtures/typescript/syntax/unicode_line_terminators/)
  (`.ts` deliberately; see `INTENTIONAL_TS` in `ts_fixture_audit`), whose input
  `tests/loc_definition.rs` grades along with every other fixture input and the
  lone-`<CR>` cases no fixture can hold.

TypeScript's compat behaviors live in the **conversion layer** wherever possible: the
internal AST stays clean and semantic, and quirks apply only when generating
Svelte-compatible JSON. One exception sits deeper by design: the radix
digit-fold runs in the parser (the internal numeric value is the folded one —
formatting reads raw source, and every JSON consumer wants acorn's value, so
a spec-rounded internal value would have no consumer). `loc` is no quirk site
at all: it follows one definition per document, computed from the emitted
offsets at write time (§Svelte Template Corrections).

**At-rule preludes — source-extracted at the boundary.** The public `Atrule.prelude` is reproduced from the raw source span (`strip_css_comments(span.text(source))`) for every prelude shape — the structured `@import`/`@scope`/`@supports`/`@container`, raw `@media`, and the raw path (`@layer`, `@keyframes`, `@namespace`, `@page`, …) — so it stays byte-for-byte with Svelte's verbatim string even on non-canonical whitespace (`@layer a , b` → `a , b`; `@namespace url(  x  )` → `url(  x  )`). The parser still builds a _normalized_ prelude string, but it is printer-facing only: the formatter consumes it, the public AST does not. (`@media` normalizes its query; `@namespace` is value-normalized to match postcss; other raw at-rules keep the prelude verbatim — all only on the formatter side.) The internal-vs-public split is therefore complete for preludes.

### Escape Handling Layers

Understanding CSS escapes requires understanding 5 layers:

1. **CSS Syntax**: `\\` = one literal backslash
2. **Lexer Tokens**: Escapes preserved as-is
3. **Parser AST**: Semantic representation (no compat behaviors)
4. **JSON Serialization**: the wire writer's JSON string escaping (`JsonWriter::string`, byte-identical to `serde_json`) escapes backslashes
5. **Shell/Testing**: Additional escaping

The same backslash: source `\\` (2 bytes) → Svelte value `\\\\` (4 bytes) → JSON `\\\\\\\\` (8 bytes)

### Svelte Source References

- `node_modules/svelte/src/compiler/phases/1-parse/read/style.js`
  - `read_value()` (the `value += '\\' + char` escape branch) — backslash doubling

---

## Svelte Behavior Reference

Documentation of Svelte parser behavior (not compat behaviors or corrections).

### Directive Modifiers

Svelte's parser accepts `|modifier` syntax on all directive types (permissive parsing), but only three have official support:

- `OnDirective` — `on:event|mod` — `preventDefault`, `stopPropagation`, `stopImmediatePropagation`, `passive`, `nonpassive`, `capture`, `once`, `self`, `trusted`
- `TransitionDirective` — `transition:|mod`, `in:|mod`, `out:|mod` — `local`, `global`
- `StyleDirective` — `style:prop|mod` — `important`

Directives without official modifiers: `AnimateDirective`, `BindDirective`, `ClassDirective`, `LetDirective`, `UseDirective`.

**tsv behavior**: Every directive carries a `modifiers` array, and tsv preserves the modifier text **verbatim for all eight directive types** — matching Svelte's permissive runtime parser exactly, including unofficial modifiers on the five types whose published `.d.ts` declares none (`use:foo|bar` → `['bar']`, `on:click|preventDefault|bogus` → `['preventDefault', 'bogus']`, in both parsers). So this is **not** a `_svelte_divergence` — tsv's parser AST matches Svelte's. On **format**, the two formatters diverge for the five types without official support: prettier-plugin-svelte silently drops the `|mod` text, while tsv preserves it — a `_prettier_divergence` (content preservation), pinned by [modifier_preservation](../tests/fixtures/svelte/directives/modifier_preservation_prettier_divergence/). See [conformance_prettier_svelte.md §Svelte: Attributes](./conformance_prettier_svelte.md#svelte-attributes).

**Reference**: `svelte/packages/svelte/src/compiler/types/template.d.ts`

### Template Whitespace (`clean_nodes`)

Svelte deals with template whitespace at **compile time**, not parse time. The parser — and tsv's drop-in AST — keeps every whitespace character verbatim: boundary runs, inter-sibling runs, and whitespace-only `Text` nodes all appear in the AST byte-for-byte, so no whitespace behavior here is a `_svelte_divergence`. The trimming happens in the transform phase (`clean_nodes`): comments are removed first (unless `preserveComments`), whitespace-only text nodes at a fragment's edges are dropped, and the first/last text node's edge run is stripped — unconditionally, for **every** fragment in the language (element/component content and block bodies alike), even when the neighbor is an `ExpressionTag`. Interior runs collapse to one space (text adjacent to an `ExpressionTag` stays verbatim). The whitespace set is `[ \t\r\n]` exactly — NBSP and other Unicode spaces are content. Exemptions: `preserveWhitespace` and `<pre>`/`<textarea>` subtrees.

The **formatter** mirrors this: in inline layout tsv deletes exactly the render-free boundary runs `clean_nodes` deletes — a `_prettier_divergence`, cataloged in [conformance_prettier_svelte.md §Svelte: Inline content block-style](./conformance_prettier_svelte.md#svelte-inline-content-block-style) (elements) and [§Svelte: Blocks](./conformance_prettier_svelte.md#svelte-blocks) (block sections). tsv is deliberately more conservative than the compiler in one respect: comments **block** the trim (they are treated as nodes rather than removed first), so the formatted output renders identically under `preserveComments` too. `<svelte:options preserveWhitespace />` is not detected — any reformatting is already render-visible under it (prettier behaves the same).

Where the formatter rewrites an **interior separator's spelling** it is answering to the *browser's* whitespace collapse rather than to `clean_nodes`, and the two do not agree everywhere. `clean_nodes` collapses only where neither neighbor is an `ExpressionTag`, so `{a}⇥{b}` reaches compiled output with its tab intact while `<code>a</code>⇥<code>b</code>` compiles to a single space; tsv (and prettier) print both as one space, which is render-identical under `white-space: normal` — the model `tsv_debug`'s `svelte-render-key` oracle and `render_normalize` both implement — and divergent under `pre`/`pre-wrap`. tsv already relies on that same browser model wherever a spaced tag pair packs on a block-style content line and breaks per width, respelling the space before the tag that would overflow as a newline.

The **character class** that decides all of this is `whitespace::is_collapsible_ws` = `[ \t\n\r]`, matching `clean_nodes`' `regex_not_whitespace` rather than Rust's `is_ascii_whitespace` or prettier-plugin-svelte's `[\t\n\f\r ]`, both of which are one character wider. A **form feed** (U+000C) is rendered content per CSS — white-space processing reaches only U+0020, U+0009 and segment breaks — so tsv preserves it verbatim in every position, where prettier respells it as a space. That is a `_prettier_divergence` no corpus diff against prettier can surface, since prettier shares the wider class: [conformance_prettier_svelte.md §Whitespace: Form feed](./conformance_prettier_svelte.md#whitespace-form-feed).

**Entity-encoded whitespace** (`&#9;`, `&#x20;`, `&Tab;`) splits the question in two, and tsv answers each on its own axis. Svelte tests the decoded `data`, so such a node is whitespace to `clean_nodes`; tsv's whitespace *scalars* test `raw`, as prettier does (`node.raw || node.data`), so it is **content** to them and its bytes print verbatim — respelling an entity is a content edit, and that half is deliberate. But the two *layout* questions asked about a separator are about what the characters are, not how they are spelled, so both read the decoded text: "does this node carry a word for a `fill` to pack?" (no — so it is not the run's prose) and "is this separator interchangeable with a plain space?" (yes for whitespace the compiler collapses, no for an `&nbsp;`, which renders as itself). An entity separator therefore lays out exactly like the literal character it decodes to, while keeping its own spelling — [inline_separator_entity_newline](../tests/fixtures/svelte/elements/inline_separator_entity_newline/) and [inline_separator_entity_collapse](../tests/fixtures/svelte/elements/inline_separator_entity_collapse_prettier_divergence/).

**Reference**: `svelte/packages/svelte/src/compiler/phases/3-transform/utils.js` (`clean_nodes`), `phases/patterns.js` (the whitespace regexes)

#### Source `trimEnd` — one parse-time whitespace decision, and it agrees

One whitespace decision *is* made at parse time. Svelte's parser opens with
`this.template = template.trimEnd()` (`phases/1-parse/index.js`) — JS's `trimEnd`,
i.e. ECMAScript `WhiteSpace` ∪ `LineTerminator`. tsv's counterpart (`parser/mod.rs`, the
trailing-text capture) asks the same class, through `whitespace::is_svelte_ws`. It is **not**
a divergence, and is recorded here because reaching for Rust's `str::trim_end` there is the
obvious thing to do and was wrong in **both** directions at once:

| Trailing code point | JS `trimEnd` | Rust `trim_end` | What Rust's class did |
| --- | --- | --- | --- |
| `U+FEFF` (`<ZWNBSP>`) | strips | keeps | tsv emitted a trailing `Text` node Svelte does not |
| `U+0085` (`<NEL>`) | keeps | strips | tsv dropped the trailing `Text` node Svelte emits |

Every other separator (`U+00A0`, `U+2000`, `U+202F`, `U+3000`, `U+180E`, `U+200B`) is in both
classes or in neither, so it round-trips — which is why a single-witness test would have
graded a half-fix as done. Both directions are pinned by
[syntax/whitespace/trailing_text_unicode_space](../tests/fixtures/svelte/syntax/whitespace/trailing_text_unicode_space/),
whose `input` ends in a `<NEL>` that survives as a `Text` node and whose variants pad it with
JS-`\s` members that do not. The trimming is trailing-position-only — a leading or interior
occurrence, and any occurrence inside an element, is unaffected either way.

The class question generalizes past this site: `tsv_svelte`'s
[`whitespace.rs`](../crates/tsv_svelte/src/whitespace.rs) module doc carries the crate's rule
and the other sites where the same reach was the whole bug.

---

## Depth Limits

tsv refuses a document nested deeper than 256 wire levels, or holding a left-nested chain
(an operator, member, call or type chain) longer than 6,000 spine units, with a syntax
error — `Nesting exceeds tsv's depth limit of 256 wire levels`, or `Chain of operators, member
accesses, calls, assertions or type suffixes exceeds tsv's length limit` — in every
language and across the islands of a Svelte document, which share one count. Svelte's
parser, acorn and acorn-typescript accept deeper input, until V8's own stack stops them
with a `RangeError`. How deep that is depends on the Node running the oracle, not on the
oracle's packages, so CI's Node and a local one can answer such an input differently. Since
those parsers accept deeper input, the limit is a **sanctioned over-rejection on a floor**:
every walk tsv runs over an accepted tree — the wire writers, the printers, the type strip —
recurses, and an overflow aborts the host process rather than raising an error, so a tree
too deep for the stack contract is not built. The nesting counted includes the grouping
parens a format would add, so the formatted output of an accepted document always parses
again. Every input the conformance gates parse sits under both limits (the closest, tsc's
binder stress files, near the spine limit); real code nests and chains far below either.

The limits, what they count, how they are sized and the stack contract they keep are in
[cli.md §Recursion Depth](./cli.md#recursion-depth); `tests/depth_limit.rs` pins the
refusal one level past each limit, shape by shape (no fixture: the inputs are generated).

---

## Related

- ./conformance_svelte_ts.md — the TypeScript parser's corrections catalog
- ./conformance_prettier.md — Prettier formatter differences
- ./checklist_css.md — CSS feature matrix
- ./fixture_overview.md — Fixture system details
