# Number abutting a number in a prelude

The prelude side of
[number_abutting_number](../../values/numbers/number_abutting_number_prettier_divergence/): a
`@media`, `@custom-media`, `@supports` or `@import` prelude keeps the bytes of a number the
next one abuts, since normalizing it re-reads the pair (CSS Syntax 3 §4.3.3, §4.3.12).

- **tsv**: `(a: 1.0.0px)` is kept.
- **prettier**: `@media (a: 1.0.0px)` → `(a: 10px)`; `@supports (a: 1.0.0px)` → `(a: 1.0px)`
  → `(a: 1px)`.

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules)
("Number abutting a number in a prelude").
