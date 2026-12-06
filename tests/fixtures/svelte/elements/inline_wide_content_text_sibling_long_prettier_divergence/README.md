# inline_wide_content_text_sibling_long_prettier_divergence

The companion to `inline_wide_content_trailing_long`: a wide inline element whose **prose content**
overflows, but here the following text (`mid`) is **non-terminal** — another inline element
(`<b>`) follows it.

tsv lays the element out **block-style** (both tags intact, the over-wide content on its own
line — prettier does the same), and the non-terminal text **hugs the intact closing tag**:
`</a> mid <b>x</b>`. The tail boundary's **space** spelling after an
inline element is a per-width fill decision measured from the closing tag's own column, however
the element came to be multiline; an authored **newline** there instead follows the element's
rendered layout — preserved beside a multiline-rendering unwrapped element, reflowed beside a
fitting one (the layout-keyed rule, §"An authored newline after the closing tag" in the catalog).
The per-width claim here is this fixture pins the prose-content case of the same rule
`inline_wide_element_content_tail_long` pins for element-child content at the exact 100/101
boundary, and the terminal case (`inline_wide_content_trailing_long`) hugs under the same
principle.

The **second case** swaps the preceding text for an inline **element** sibling (`<span>a</span>`),
so the wide element sits in its inline-sibling wrap. What sibling kind precedes the wide element
cannot change where its tail breaks: the wrap's other side *flows* (an element's separator
spellings converge), so the tail takes the same per-width hug. The one shape that instead keeps
the joint element+boundary measurement was a **text-only** element in a wrap whose other side
does **not** flow — a spaced comment or a control-flow block — where two boundaries met on one
element and resolved outside-in. That scope is **retired**: the fusion was conditioned on the
wrap, which its own leading break destroys, so it broke at the width where the element lays its
content out block-style (`inline_sibling_drop_tail_wide_long`). Every non-terminal tail now takes
the per-width answer, whatever precedes the element; see `inline_sibling_drop_tail_flow_long`.

The `unformatted_ours_*` variants pin idempotence: the single-line and one-line-content authorings
both normalize to the hugged form in one pass.

## Prettier's forms

Prettier lays the element's content out block-style as tsv does, but groups the tail boundary WITH
the element, so once the element is multiline the tail always drops — it never holds the hugged
form:

| file | authoring | claim |
| --- | --- | --- |
| `output_prettier.svelte` | prettier from `input` | the block-style content with the hugged tail re-broken to its own line (`</a>⏎\tmid <b>x</b>`); a form prettier keeps stable. tsv keeps it too: an authored newline after a multiline-rendering element is preserved, in both cases |
| `unformatted_ours_compact.svelte` | everything on one line | tsv → `input` in one pass; prettier → `output_prettier` |
| `unformatted_ours_multiline.svelte` | content on one line inside a multiline `<p>` | tsv → `input` in one pass; prettier → `output_prettier` |
| `unformatted_prettier_compact.svelte` | the dangled authoring: the tag delimiters dangle around the over-width content (`>…</a⏎>`), the tail on its own line | prettier → `output_prettier`; tsv lays the content out block-style and keeps the authored newline tail, landing on `output_prettier` too |

So the divergence is the space spelling alone: from `input` and every one-line authoring tsv hugs
`</a> mid`, prettier breaks it.

The boundary tsv folds is inter-node whitespace that renders as one space either way, so the
output renders identically to the input.

## Reason

Two deliberate choices, the second the one that still diverges:

1. **Block-style content** — tsv keeps printWidth a hard limit and lays the element out block-style
   (both tags intact, content on its own indented line); prettier takes the same layout.
2. **The non-terminal tail's space spelling hugs per width** — hug when it fits, break when it
   does not — where prettier's element-grouped boundary always breaks once the element is
   multiline. An authored **newline** tail is layout-keyed instead, and beside these
   multiline-rendering elements it is preserved — see the catalog entry cited below.

See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style).
