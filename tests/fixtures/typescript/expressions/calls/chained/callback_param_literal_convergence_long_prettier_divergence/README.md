# callback_param_literal_convergence_long_prettier_divergence

A member chain of two calls whose last call takes a callback with an object or mapped type, written
flat, on a parameter that does not hug the parentheses — one of several, one with a default value, one
behind a comment — too wide for that parameter's own line inside the expanded chain, while the
chain's first line up to the call's `(` fits. Both formatters share one fixed point — the chain
stays flat, the arguments break out and the type breaks inside the parameter list — but prettier
needs 2 passes to reach it from the flat authoring; tsv converges in one.

## Pattern

Source (flat): `const v1 = obj.a(x).fn((a: { …wide… }, i: number) => {…});`

- **Prettier pass 1** (unstable): the flat type carries no forced break, so the chain's one-line
  measurement reads the whole flat content, overflows, and the chain expands — the arguments and
  the parameter list break out, and the type, unfittable on the parameter's own line, breaks for
  width.
- **Prettier pass 2** (stable): the now-multiline type re-reads as authored-expanded (its newline
  after `{`), so the arguments holding it are broken and the chain's one-line measurement
  truncates at the `(` — the line up to it fits, and the chain collapses back to flat.

tsv prints the pass-2 form directly, for a callback that is the last argument or the first of
two, for a `function` after another argument, for a block and an expression body, and in every
position the chain can sit. `unformatted_ours_flat` is the flat authoring (ours normalizes in one
pass; prettier's first pass is pinned by `prettier_intermediate_flat`); `unformatted_expanded` is
that first pass as an authoring, the broken chain, which both formatters take to `input` in one
pass.

The fixture pins the width: at 100 the parameter's line inside the expanded chain
holds the type flat, its comma included when another parameter follows, so the broken chain is the
shared stable form. One char wider and the chain stays flat with the type broken, even where the
parameter's shallower line there would hold it flat.

Controls, one form in both formatters: a chain of three calls, or an earlier call taking a function argument (prettier's
`lastGroupWillBreakAndOtherCallsHaveFunctionArguments`), keeps the broken chain, and a lone
`function` keeps the hug, its parameters broken inside
it. A default value that breaks keeps the broken chain too, the type flat (`v16`, `v17`).

## Reason

Prettier bug (non-idempotent): from the flat authoring prettier's first pass is not a fixed
point. tsv prints prettier's own settled form in one pass — a convergence-speed divergence with a
single authoring-independent fixed point.

See [conformance_prettier_ts.md §TypeScript](../../../../../../../docs/conformance_prettier_ts.md#typescript) (Member-chain callback parameter type convergence).
