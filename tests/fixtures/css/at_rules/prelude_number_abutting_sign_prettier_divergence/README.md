# Number abutting a sign in a prelude

The declaration value's rule
([number_abutting_sign](../../values/numbers/number_abutting_sign_prettier_divergence/)) in a
prelude whose numbers normalize: `1e+.50` is the dimension `1e` and the number `+.50` (CSS Syntax 3
§4.3.12), and a leading zero would make the pair `1e+0` and `.5`.

- **tsv**: the number behind the sign keeps its bytes.
- **prettier**: `1e+.50` → `1e+0.5`, on both readers.

Where the number ahead keeps an exponent of its own (`5e0e+0.5` under `@media`, which normalizes no
number with an unknown unit) the pair cannot be read as one, and it normalizes in both formatters.

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules)
("Number abutting a sign in a prelude").
