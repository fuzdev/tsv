# return_type_brace_convergence_long_prettier_divergence

A signature with one parameter whose return type holds an object or mapped type written flat
(`Promise<{ … }>`), too wide for the line it stands on once the parameter is broken out. Both
formatters share one fixed point — the parameter stays on the signature's line and the object type
breaks — but prettier needs 2 passes to reach it from the flat authoring; tsv converges in one.

## Pattern

Source (flat): `function fn(id: string): Promise<{ …wide… }> {`

- **Prettier pass 1** (unstable): `shouldGroupFunctionParameters` asks whether the return type
  *is* broken (`willBreak`). The flat object type is not, so the parameters break with the
  signature, and the object type, unfittable on the `): …` line, then breaks for width.
- **Prettier pass 2** (stable): the now-multiline object type re-reads as authored-expanded (its
  newline after `{`), so the return type will break, the parameters group on their own, and the
  parameter goes back on the signature's line.

tsv prints the pass-2 form directly. `unformatted_ours_flat` is the flat authoring (ours
normalizes in one pass; prettier's first pass is pinned by `prettier_intermediate_flat`).

The window is exact, and the fixture pins its boundary for each kind of line an object type
stands on: the return type's own line up to the body's `{`, a hugged object pattern's from its
`}`, a type argument's or a tuple element's through its comma, and a union member's from its `|`
(the last member of a bare union through the body's `{`). A reference in a union that hugs
(`Promise<{ … }> | null`) takes the same lines. At 100 the object type fits flat below
the broken-out parameter, which is the shared stable form; one char wider and the parameter stays.

Controls, each prettier's first pass and settled form alike, the parameter broken out where there
is one to break: two parameters, no parameter and a constrained type parameter, none of which group
the parameters; a destructured parameter whose own object type hugs, which breaks inside its braces;
a default written open; an index that breaks in place of the object type; and a union that takes the
next line whole.

## Reason

Prettier bug (non-idempotent): from the flat authoring prettier's first pass is not a fixed
point. tsv prints prettier's own settled form in one pass — a convergence-speed divergence with a
single authoring-independent fixed point.

See [conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript) (Sole-parameter return type convergence).
