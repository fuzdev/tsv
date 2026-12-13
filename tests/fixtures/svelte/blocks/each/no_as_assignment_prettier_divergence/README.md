# Assignment at an `{#each}` head with no `as` binding

An assignment that is the whole head of an `{#each}` with no `as` binding prints bare:
`{#each x = y}`. Everywhere else a braced value takes a clarity pair around an assignment
(`{@html (a = b)}`, `{#each (x = y) as z}`), but Svelte rejects every parenthesized head of an
`{#each}` with no `as` — `{#each (xs)}` included. It reads the head's expression, then sets its
position to the expression's own end, which leaves out the pair, so the `)` stands where it
expects the `}` or the `,`. The bare assignment is the one spelling of the head that parses.

- **tsv**: prints the head bare for every assignment operator and target (`+=`, `||=`, a chain
  `a = b = c`, a member and a destructuring target), ahead of the index and the key (`, i`,
  `, i (i)`), and inside `<pre>`. A pair inside the value prints as anywhere else
  (`a = (b, c)`). A value that ends on an `as` assertion keeps a pair around the assertion
  (`a = (b as A)`, `a = () => (xs as A)`): bare, Svelte would read the assertion's type as the
  context binding, the reading
  [no_as_trailing_assertion](../no_as_trailing_assertion_prettier_divergence/) pins; a value
  that ends on `satisfies` ends no binding. A comment keeps its place (`c1`, `c2`, `c6`, `c7`),
  and a pair the author wrote that holds one at the value's end is kept, whatever the value
  (`c3`, `c4`, `c5`, `c8`–`c13`), since Svelte rejects a comment before the head's `}` or `,`;
  a sequence's own pair holds a `//` likewise, opened on its own lines (`c14`). A head a
  `// prettier-ignore` freezes keeps the author's text and takes no pair around it either.
- **prettier**: adds the clarity pair (`output_prettier.svelte`), which no parser accepts, so
  its own next pass throws.

With an `as` binding the pair is kept: that head is read up to its `as`, so the pair is
whole (`{#each (x = y) as z}`, the control).

The width boundary is
[no_as_assignment_long](../no_as_assignment_long_prettier_divergence/).

See
[conformance_prettier_svelte.md §Svelte: binding-less `{#each}` head ending on an assertion or an assignment](../../../../../../docs/conformance_prettier_svelte.md#svelte-binding-less-each-head-ending-on-an-assertion-or-an-assignment)
and [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index.
