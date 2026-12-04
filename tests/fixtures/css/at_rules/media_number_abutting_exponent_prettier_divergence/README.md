# Number abutting an exponent in a media query

`1e1.50` is the number `1e1` and the number `.50` (CSS Syntax 3 §4.3.12), the run of
[prelude_number_abutting_number](../prelude_number_abutting_number_prettier_divergence/) where
prettier never settles.

- **tsv**: keeps the bytes.
- **prettier**: gives the second number a leading zero, which joins the exponent
  (`1e1.50` → `1e10.5` → `1e100.5` → …), a larger power of ten on every pass.

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules)
("Number abutting a number in a prelude").
