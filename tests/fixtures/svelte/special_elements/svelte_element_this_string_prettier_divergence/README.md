# svelte_element_this_string_prettier_divergence

A brace-wrapped string literal in `<svelte:element this={…}>`. Written directly
(`this={'hello'}`), both formatters keep the expression form and honor `singleQuote`
(`unformatted_ours_double_quotes.svelte`'s `this={"hello"}` reaches `input` under both).
What diverges is anything **between the `{` and the literal**: prettier then collapses the
whole binding to the plain attribute `this="hello"` — a structural rewrite, not a quote
swap — while tsv keeps the expression form.

tsv:

```svelte
<svelte:element this={/* c */ 'hello'}></svelte:element>
```

Prettier:

```svelte
<svelte:element this="hello"></svelte:element>
```

Two things trigger the collapse, and the second also loses content:

- a *parenthesized* literal, `this={('hello')}`. tsv strips the redundant parens
  but keeps the expression form, `this={'hello'}`.
- a *leading comment*, `this={/* c */ 'hello'}` (input line 2). Collapsing to a
  plain attribute leaves the comment nowhere to go, so prettier **drops** it; tsv
  keeps both the comment and the expression form. The comment positions that
  prettier does preserve live in
  [syntax/comments/expr_special_this](../../syntax/comments/expr_special_this/).

The plain (unbraced) `this="hello"` HTML attribute and non-literal expressions
(`this={tag}`, concatenations, template literals) are unaffected — covered by
[svelte_element_this](../svelte_element_this/) (both formatters keep them stable).

`unformatted_ours_paren.svelte` holds the paren inputs (tsv normalizes them to
`input`); `variant_paren_collapse.svelte` holds prettier's collapsed target (both
formatters keep it stable), pinning prettier's output via the cross-path discovery
rule. `output_prettier.svelte` is prettier's form of `input`: line 1 unchanged, line 2
collapsed with its comment dropped.

## Reason

◆content_preservation — prettier-plugin-svelte's `this={…}` printer takes the unbraced
branch whenever the `{` does not directly precede the literal, so a leading comment has
nowhere to print and is lost. tsv delegates the expression to the normal JS printer,
which keeps the comment and the binding's form.

See [conformance_prettier_svelte.md §Svelte: Elements](../../../../../docs/conformance_prettier_svelte.md#svelte-elements).
