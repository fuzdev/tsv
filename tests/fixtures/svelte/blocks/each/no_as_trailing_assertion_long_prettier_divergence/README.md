# Trailing `as` assertion at a long `{#each}` head with no `as` binding

The width boundary of
[no_as_trailing_assertion](../no_as_trailing_assertion_prettier_divergence/): an arrow body
that ends the head on an `as` assertion keeps the pair around the assertion at every width.

- **tsv**: at exactly 100 characters the head stays on one line, pair included, and the body
  drops to its own line; at 101 the head breaks after the arrow, the pair around the assertion
  on the indented line and the `}` at the tag's base. An arrow body's conditional broken
  across lines prints with no pair of the arrow's around it, and the arrow in its alternate
  keeps the pair around the assertion.
- **prettier**: strips the pair and width-wraps nothing in a block head but a member chain
  (`output_prettier.svelte`), so the type becomes the context binding. A head broken the way
  tsv breaks it would lose the binding-less reading too: a bare assertion followed by a line
  break and the `}` is the same binding.

See
[conformance_prettier_svelte.md §Svelte: binding-less `{#each}` head ending on an assertion or an assignment](../../../../../../docs/conformance_prettier_svelte.md#svelte-binding-less-each-head-ending-on-an-assertion-or-an-assignment)
and
[conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).
