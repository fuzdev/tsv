# Number abutting an escape in a prelude

The prelude side of
[number_abutting_escape](../../values/numbers/number_abutting_escape_prettier_divergence/): a
`@media`, `@custom-media`, `@supports` or `@import` prelude keeps the bytes of a number directly
behind an escape or its terminator, since a leading zero joins the escaped name (CSS Syntax 3
§4.3.7).

- **tsv**: `(a: \31 .50px)` is kept.
- **prettier**: `(a: \31 .50px)` → `(a: \31 0.5px)`, the ident `10` and the dimension `.5px`.

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules)
("Number abutting an escape in a prelude").
