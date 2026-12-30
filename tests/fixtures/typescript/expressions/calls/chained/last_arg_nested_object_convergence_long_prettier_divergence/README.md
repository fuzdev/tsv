# last_arg_nested_object_convergence_long_prettier_divergence

A member chain whose last call ends in an object literal that isn't the call's sole argument
as such: the last of several arguments, an object under a cast, the body of an arrow that is
the last of several arguments, or the last argument of a call or `new`
expression that is itself the argument or an arrow's body. The object is written flat and too
wide for its line inside the expanded chain, while the chain's first line up to the break fits.
Both formatters share one fixed point — the chain stays flat and the object breaks — but
prettier needs 2 passes to reach it from the flat authoring; tsv converges in one.

The sole object argument, and the sole arrow whose body is one, are
[last_arg_hug_convergence_long](../last_arg_hug_convergence_long_prettier_divergence/).

## Pattern

Source (flat): `const a1 = expr.fn1().fn2(b, { …wide… });`

- **Prettier pass 1** (unstable): the flat object carries no forced break, so the chain's
  one-line measurement reads the whole flat content, overflows, and the chain expands — the
  object, unfittable on its line there too, breaks for width.
- **Prettier pass 2** (stable): the now-multiline object re-reads as authored-expanded (its
  newline after `{`), so the one-line measurement ends at the first break ahead of or at the
  object — the line up to it fits, and the chain collapses back to flat.

tsv prints the pass-2 form directly. `unformatted_ours_flat` is the flat authoring (ours
normalizes in one pass; prettier's first pass is pinned by `prettier_intermediate_flat`);
`unformatted_expanded` is that first pass as an authoring, which both formatters take to
`input` in one pass.

The fixture pins the width at both of the lines the object can sit on: the
call's own line in the expanded chain (`a2`, `a3`), and one level below it where the argument
takes a line of its own (`a11`, `a12`). At 100 that line holds the object flat, so the broken
chain is the shared stable form; at 101 the chain stays flat. An earlier call that takes a
function argument keeps the expanded chain in both formatters.

The object must be what breaks on that line. The expanded chain is the settled form where the
arguments ahead of the object overflow and break out (`a18` to `a20`), and where a cast's type
breaks instead (`a21` to `a23`). It is too for an object that does not hug and fits on a line of its
own, behind another object, under a `!` or ahead of a block comment (`a24`, `a25`, `a27`). A line
comment behind the object breaks the arguments out by itself, and the object stays flat (`a26`).

## Reason

Prettier bug (non-idempotent): from the flat authoring prettier's first pass is not a fixed
point. tsv prints prettier's own settled form in one pass — a convergence-speed divergence with
a single authoring-independent fixed point.

See [conformance_prettier_ts.md §TypeScript](../../../../../../../docs/conformance_prettier_ts.md#typescript) (Member-chain wide-last-argument hug convergence).
