# type_arg_later_object_intersection_long_prettier_divergence

A member chain whose last call's type argument holds an intersection with an object type after
its first member (`{…} & { x: 1 }`) — as the sole type argument, inside a reference
(`Promise<…>`), or as a function type's parameter — or a member after the first that holds one
(`{…} & Partial<{ x: 1 }>`), too wide for the chain to stay flat, inside the band where
prettier's first pass expands the chain and breaks that later object type for width. tsv keeps
that first pass, the expanded chain, as its fixed point; prettier's second pass collapses the
chain onto one line with the `<…>` broken around the intersection, and holds there.

## Pattern

Source (flat): `const rows1 = db.where(filter).select<{ …wide… } & { x: 1 }>(columns);`

- **Prettier pass 1** (`input`): the chain's one-line measurement reads the whole flat type
  argument, overflows, and the chain expands; an object type takes no line from the `&` beside
  it, so the later object type breaks for width.
- **Prettier pass 2** (`output_prettier`, stable): the broken object type re-reads as
  authored-expanded (its newline after `{`), so the `<…>` holding it is broken, the chain's
  one-line measurement ends at the `<`, and the chain collapses back onto one line.

tsv does not read that broken member as a forced break of the `<…>`, and keeps the expanded
chain: reading it as forced would follow prettier's second pass, so tsv's own first pass from the
flat authoring would not be a fixed point. Both formatters take the flat authoring to
`input` in one pass; no variant marker records that, since `input` is not a form prettier keeps.

## Reason

Prettier bug (non-idempotent): prettier does not keep its own first pass. tsv keeps that first
pass, the form it prints from the flat authoring, rather than oscillate between the two.

See [conformance_prettier_ts.md §TypeScript](../../../../../../../docs/conformance_prettier_ts.md#typescript) (Member-chain type argument with a later object type in an intersection).
