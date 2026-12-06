# inline_glued_both_breaking_content_prettier_divergence

An inline element glued to text on **both** sides whose content breaks however it is laid out —
a child element holding a control-flow block, an `{#await}` branch holding block elements, a
snippet whose body breaks, a child whose attribute value spans lines, a multi-line comment, a
`prettier-ignore`d child whose frozen bytes span lines — lays out **block-style**:
both tags intact, the content on its own indented lines. That is the form its spaced twin, and an
inline element holding the block directly, already take. The closing-`>` dangle a glued-both
element otherwise takes keeps its content inline, so it has no form for content that cannot be.

Prettier takes the block-style form for most cases too, and keeps `input.svelte` stable, so the
divergence is one of normalization. Where its forms still differ:

- a breaking child or a child with a multi-line attribute after a spaced sibling — prettier keeps
  the opening tag at the end of the text line and opens the child there (`text2 <strong>⏎…`), where
  tsv moves the whole intact child to its own line (the break-before rule of
  [§Moving a run](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units));
- the snippet body and the `{#await}` branches — from a one-line authoring prettier hugs them to
  the block's delimiters (`{#snippet fn()}<strong>⏎…</strong>{/snippet}`,
  `{#await promise}text2{:then value}<div>block1</div>⏎…{/await}`);
- a multi-line comment — prettier keeps the hug as written
  (`text1<span>text2 <!-- a⏎b --> text3</span>text4`), from a one-line authoring even the
  enclosing `<div>`'s content.

The files:

- `unformatted_ours_compact.svelte` — each case authored on one line (bar the frozen bytes); tsv
  normalizes it to `input.svelte`, prettier to `prettier_variant_compact.svelte`.
- `unformatted_ours_spaces.svelte` — the same with padded content boundaries, which the compiler
  trims; prettier normalizes it to `prettier_variant_spaces.svelte` (which also keeps the padding
  inside `<i> inline1 </i>` and around the comments).
- `unformatted_ours_hug.svelte` — the tags hugged around the break, the content at the
  container's indent (`text1<span>text2⏎<strong>…</strong></span>text4`); prettier normalizes it
  to `prettier_variant_hug.svelte`, which matches `input.svelte` except that the two cases whose
  multi-line comment is a direct child keep the hug.
- `unformatted_ours_dangle.svelte`, `unformatted_ours_hug_dangle.svelte` — the dangled authorings
  (`<span⏎\t\t>text2 <strong⏎\t\t\t>{#if cond}…{/if}</strong⏎\t\t></span⏎\t>`), from one line and
  from the hugged lines.
- `prettier_variant_compact.svelte`, `prettier_variant_spaces.svelte`,
  `prettier_variant_hug.svelte` — prettier's stable forms of the compact, spaced and hugged
  authorings; tsv normalizes each to `input.svelte`, as it does every `unformatted_ours_*` file.

The frozen child beside prose is the case where the hugged form is not even stable: the prose
wraps against the closing tag, and the next pass reads that line break as authored.

Every form renders identically: the content boundaries are trimmed at compile, and every glued
boundary stays glued.

## Reason

Design choice: content that goes multiline lays out block-style whatever made it multiline. See
[conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
(§Moving a run: break-before, travel, and welded units — the glued-both bounds).

## Related

- [inline_glued_both_dangle_long](../inline_glued_both_dangle_long_prettier_divergence/) — the dangle this bounds, on
  content that stays inline
- [nested_script_style_glued_inline_edge_prettier_divergence](../nested_script_style_glued_inline_edge_prettier_divergence/)
  — the same bound reached by a nested `<script>` / `<style>` whose body breaks
- [multiline_inline_parent_long](../../syntax/prettier_ignore/multiline_inline_parent_long/)
  — a frozen node spanning lines in an inline element that is not glued to its siblings
