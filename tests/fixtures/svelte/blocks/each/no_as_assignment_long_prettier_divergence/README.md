# Assignment at a long `{#each}` head with no `as` binding

The width boundary of [no_as_assignment](../no_as_assignment_prettier_divergence/): the
assignment prints bare at every width.

- **tsv**: at exactly 100 characters the head stays on one line and the body drops to its own
  line; at 101 the assignment breaks after its operator, the value on the indented line and the
  `}` at the tag's base.
- **prettier**: adds the clarity pair and width-wraps nothing in a block head but a member
  chain (`output_prettier.svelte`); the pair does not parse, so its own next pass throws.

See
[conformance_prettier_svelte.md §Svelte: binding-less `{#each}` head ending on an assertion or an assignment](../../../../../../docs/conformance_prettier_svelte.md#svelte-binding-less-each-head-ending-on-an-assertion-or-an-assignment)
and
[conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).
