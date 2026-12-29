# function_type_return_brace_convergence_long_prettier_divergence

The signatures without a body — function and constructor types, interface members, a property of
function type, `declare function`, an abstract method — with one parameter and a return type that
holds an object type written flat, too wide for the line it stands on once the parameter is broken
out. Both formatters share one fixed point, the parameter on the signature's line and the object
type broken, but prettier needs 2 passes to reach it from the flat authoring; tsv converges in one.

## Pattern

Source (flat): `type A = (id: string) => Promise<{ …wide… }>;`

- **Prettier pass 1** (unstable): the flat object type does not make the return type `willBreak`,
  so the parameter breaks out, and the object type then breaks for width on the `) => …` line.
- **Prettier pass 2** (stable): the object type re-reads as authored-expanded, the parameters
  group on their own, and the parameter goes back on the signature's line.

tsv prints the pass-2 form directly. `unformatted_ours_flat` is the flat authoring (ours
normalizes in one pass; prettier's first pass is pinned by `prettier_intermediate_flat`). The
100/101 pairs pin the boundary, which here runs through the signature's `;`.

The mechanism, and the forms with a body, are in
[return_type_brace_convergence_long](../../declarations/function/return_type_brace_convergence_long_prettier_divergence/).

## Reason

Prettier bug (non-idempotent): from the flat authoring prettier's first pass is not a fixed
point. tsv prints prettier's own settled form in one pass — a convergence-speed divergence with a
single authoring-independent fixed point.

See [conformance_prettier_ts.md §TypeScript](../../../../../docs/conformance_prettier_ts.md#typescript) (Sole-parameter return type convergence).
