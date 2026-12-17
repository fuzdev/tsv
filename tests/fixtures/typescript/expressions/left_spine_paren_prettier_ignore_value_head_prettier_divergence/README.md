# left_spine_paren_prettier_ignore_value_head_prettier_divergence

An own-line directive inside the **grouping parens the parser erases** ahead of the leftmost
construct of a **value head's** operand — `await`'s operand, `new`'s callee, a prefix unary's
operand and an angle-bracket assertion's operand. The construct the directive precedes
freezes, as everywhere on the left spine
([left_spine_paren_prettier_ignore_interior](../left_spine_paren_prettier_ignore_interior_prettier_divergence/)),
and its run is hoisted ahead of the operand: right after the keyword.

```ts
await (
	// prettier-ignore
	cond  ?  a : b
).c();
```

The run carries its own line break, so bare after the keyword it would print the directive on
the keyword's line (`await // prettier-ignore⏎(cond  ?  a : b).c()`), where the reparse reads
it as the keyword gap's and the placement floor calls it inert. Each head instead gives the run
the layout an own-line comment in its own gap takes:

- `await`, `new` and the assertion hang the operand below the keyword, the directive leading
  it on a line of its own. The next pass reads the directive in the keyword gap and freezes the
  whole operand from there, over the same bytes;
- a unary's comment-holder parens open around the operand, the directive on its own line
  inside them.

`unformatted_ours_paren_shell.svelte` is the parenthesized authoring across those hosts, both
spellings, an ordinary `// c` beside them and a Svelte `{…}` cell; `input.svelte` is the form
every cell reaches in ONE pass. The run stays with the construct that freezes — no head prints
it — so nothing is printed twice and the freeze scope is the construct's.

## Why tsv differs

Prettier leaves the directive trailing the keyword at `await` and `new` (`output_prettier.svelte`,
and its own form of the parenthesized authoring, pinned by `audit_signature_paren_shell.txt`),
a placement tsv's floor calls inert, and at the assertion it moves the directive into the cast,
trailing the type. At the unary prettier's first pass glues the directive to the operator and
its second opens the comment-holder parens tsv prints in one, except across an optional chain
(`?.`), where prettier keeps the directive glued to the operator. A head-trailing placement is
inert under tsv's classification, so the author's own-line placement is the only one that
holds the freeze across a second pass.

## Reason

◆comment_preservation ◆prettier_bug — sanctioned in
[conformance_prettier_ignore.md §Format-ignore directive](../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive)
(under *On delimiter-owned value heads, and on sequence operands*, the erased-parens entry, and
*On assignment-family value heads* for the assertion's `>`→operand gap); the governing
principle is
[conformance_prettier.md §Comment Position Philosophy](../../../../../docs/conformance_prettier.md#comment-position-philosophy).
