# prettier_ignore_through_comment_prettier_divergence

An own-line CSS directive with plain comments (and blank lines) between it and the next declaration
or rule still freezes that declaration or rule: the directive names the next construct, and a note
written under it reads as part of the same intent.

Prettier freezes only a node whose immediately previous sibling is the directive, so a comment in
between disarms it and the declaration or rule formats normally (`output_prettier.svelte`).

## Reason

The directive targets the construct the author pointed at, not the next comment node.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
