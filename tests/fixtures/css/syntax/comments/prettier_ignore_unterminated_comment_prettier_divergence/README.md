# prettier_ignore_unterminated_comment_prettier_divergence

A frozen declaration that ends its block with no `;`, and a comment after its value.

tsv: the comment is part of the declaration, so the gap ahead of it is frozen with the rest
(`b:   c   /* d */`)
Prettier: the declaration ends at its value, and the comment behind it is laid out as a node of its
own (`b:   c /* d */`, and at the block's indent on a line of its own)

## Reason

The comment belongs to the declaration with and without the directive
([trailing_value_comment](../../../declarations/trailing_value_comment_prettier_divergence/)), so a
freeze takes it whole. Prettier's own answer isn't uniform: behind a custom property's value, or with
a `;` after the comment, it freezes the gap too, which the last two cells show.
See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).

## Related

- [prettier_ignore_semicolon](../prettier_ignore_semicolon/) — the gaps the two agree on
