# Trailing `as` assertion at an `{#each}` head with no `as` binding

An `{#each}` head with no `as` binding that ends on an `as` assertion keeps a pair around the
assertion: `{#each () => (xs as A)}`. Svelte reads such a head by walking the parsed
expression for an `as` assertion that ends where the expression ends; when it finds one, it
takes the assertion's operand as the iterable and the assertion's type as the context binding.
So the bare `{#each () => xs as A}` is the head `() => xs` bound to `A` — a different
component, which compiles to different code. A pair closes the expression after the assertion
ends, so the assertion is no longer the head's last node and the head stays binding-less.

- **tsv**: keeps the pair around the outermost assertion the head ends on, through an arrow's
  expression body (an `async` arrow and a curried arrow included) and a conditional's alternate,
  ahead of the index and the key (`, i`, `, i (i)`), inside `<pre>`, around an assertion chain
  (`xs as A as B`, `xs satisfies B as A`), and around `as const`, whose bare form does not parse
  at all. An object literal the assertion opens on takes no pair of its own inside it
  (`() => ({} as A)`): the pair around the assertion already keeps its `{` from opening the
  body. A comment inside the assertion stays inside the pair (`c1`, `c2`), and a `//` trailing
  the assertion opens it (`c3`). A head a `// prettier-ignore` freezes keeps the author's text,
  pair included; a frozen node inside the head whose text ends on an assertion keeps a pair
  around the node (pinned in `tests/each_head_expression_past_assertion.rs`, since a comment
  ahead of a bare pair is a known wire difference). The pair sits on the assertion whichever
  pair the author wrote around it, the same one canonical form — the assignment twin
  (`{#each a = (b as A)}`) is [no_as_assignment](../no_as_assignment_prettier_divergence/).
- **prettier**: strips the pair (`output_prettier.svelte`), so the type becomes the binding.
  The meaning change parses and is stable from there on, so its next pass does not reveal it;
  the `as const` cell and a same-line block at the value's end (`c2`) do not parse.

Heads that print as anywhere else are controls: an assertion run that ends on `satisfies`
(Svelte's walk looks for `as` alone), and an unfrozen assertion that a pair or a token of the
printer's own already closes — an assertion that is itself a conditional's alternate, a
binary's right operand, an `await` argument, a non-null `!`, an arrow whose own pair holds the
assertion, and an assignment inside an arrow's pair, which that pair closes.

The same reading is why the long form needs the pair at every width:
[no_as_trailing_assertion_long](../no_as_trailing_assertion_long_prettier_divergence/).

See
[conformance_prettier_svelte.md §Svelte: binding-less `{#each}` head ending on an assertion or an assignment](../../../../../../docs/conformance_prettier_svelte.md#svelte-binding-less-each-head-ending-on-an-assertion-or-an-assignment)
and [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index.
