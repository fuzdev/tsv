# math_function_sum_gap_prettier_divergence

A `+` / `-` gap inside **any** math function prints as authored, not only inside `calc()`.
Prettier keeps the gap only where the nearest enclosing function is `calc()`; anywhere else
it spaces a glued `+` beside a word — `min(1px+pi)` → `min(1px + pi)`.

`◆prettier_bug`. See
[conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
— entry "Sum gap in a math function".

## Why the gap is not the formatter's to move

css-values-4 §Mathematical Expressions: *"whitespace is required on both sides of the `+`
and `-` operators"* — a rule of `<calc-sum>`, which every math function's arguments are
(`min()`, `max()`, `clamp()`, `round()`, `mod()`, `rem()`, the trigonometric and
exponential functions, `abs()`, `sign()`, and css-values-5's `progress()`, `random()`,
`calc-mix()`, `calc-interpolate()`). So `min(1px+pi)` is an invalid declaration the browser
drops, and prettier's `min(1px + pi)` is a valid one it applies: a render change. Prettier's
own `calc()` arm states the reason — print the gap "as is … due to the fact that it is not
valid syntax" — and scopes it to `calc()` alone.

An **arbitrary substitution function** (`var()`, `env()`, `attr()`, `if()`, `inherit()`,
`random-item()`, a `--dashed()` function) is substituted into the expression around it
before the math is parsed, so its fallback is math wherever the function sits in a math
function: `calc(var(--x, pi+e))` keeps its gap. Prettier reads the nearest function only,
so a `var()` clears its `calc()` rule.

Any other function is not math context: `calc(foo(a+b))` spaces the gap, as prettier does
([calc_nested_function](../calc_nested_function/)). `*` and `/` are outside the rule (the
spec lets them go without whitespace), so they keep prettier's nearest-`calc()` answer.

## Cells

| authoring | tsv | prettier |
| --- | --- | --- |
| `min(1px+pi, 2px)` | kept | `min(1px + pi, 2px)` |
| `max(1px +pi)` | kept | `max(1px + pi)` |
| `clamp(1px, 2vw+pi, 4px)` | kept | `clamp(1px, 2vw + pi, 4px)` |
| `round(up, 1px+ pi)` | kept | `round(up, 1px + pi)` |
| `calc(min(e+pi))` | kept | `calc(min(e + pi))` |
| `calc(var(--x, pi+e))` | kept | `calc(var(--x, pi + e))` |
| `min(env(safe-area-inset-top, 1px+pi))` | kept | `min(env(safe-area-inset-top, 1px + pi))` |
| `calc(--f(1px+pi))` | kept | `calc(--f(1px + pi))` |
