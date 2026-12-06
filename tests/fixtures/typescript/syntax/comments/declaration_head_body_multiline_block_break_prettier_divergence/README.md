# Divergence: declaration head→body `{` multiline block, authored break kept

A **multiline** block comment in a declaration's head→body-`{` gap that the author
**broke after** (`function a() /* x⏎y */⏎{`). The break after a multiline block is
authoring signal — the rule every other head and pre-separator gap already applies
(`const a /* x⏎y */⏎= 1`, `type A /* x⏎y */⏎= number`, `class D /* x⏎y */⏎extends E`) —
so tsv keeps it here too: the comment trails the head and the body `{` drops to its own
line, **flush with the head**.

Flush, not continuation-indented: the tail here is the body's own `{`, which owns the
indent level beneath it and must stay aligned with its closing `}`. The forced-continuation
indent belongs to a separator + value that has no block structure of its own. It is the
same landing the class/interface line-comment sibling already takes (`class A // c⏎{`).

```ts
// tsv (preserve the break)              // prettier (two landings, see below)
function a() /* x                        function a /* x
y */                                   y */() {
{                                          fn();
	fn();                                  }
}
```

Prettier answers the constructs here two different ways, none of them preservation
(`output_prettier.svelte`):

- **relocated before the parameter list** for a function declaration and a class method
  (`function a /* x⏎y */() {`) — the same destination it hoists an in-paren comment to
([open_paren_block_comment](../../../declarations/function/open_paren_block_comment_prettier_divergence/))
- **absorbed into the body** for a class, an interface, an `enum` and a `namespace`, a
  move across the `{` the comment was written outside

The constructs prettier **agrees** with tsv on — a function expression and an object method
— live in the non-divergence sibling
[declaration_head_body_multiline_block_break](../declaration_head_body_multiline_block_break/),
which also carries the two controls: a multiline block whose `{` shares its closing line
stays glued (the not-broke-after form), and a **single-line** block's breaks stay unforced
and collapse from any authored position. Only the authored break distinguishes the two,
exactly as at the value and pre-separator gaps. The own-line single-line authoring is pinned
by its three siblings — prettier
[relocates](../declaration_head_body_own_line_block_relocated_prettier_divergence/),
[keeps the break](../declaration_head_body_own_line_block_break_kept_prettier_divergence/),
or [moves it into the body](../declaration_head_body_own_line_block_enum_namespace_prettier_divergence/)
— and the inline form both formatters hold stable is
[declaration_head_body_comment](../declaration_head_body_comment/).

See [conformance_prettier.md §Authored breaks in value position](../../../../../../docs/conformance_prettier.md#authored-breaks-in-value-position)
for the rule and
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
for the catalog entry.
