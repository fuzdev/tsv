# Number abutting a number in a prelude

The prelude side of
[number_abutting_number](../../values/numbers/number_abutting_number_prettier_divergence/): a
`@media`, `@custom-media`, `@supports` or `@import` prelude keeps the bytes of a number the
next one abuts, since normalizing it re-reads the pair (CSS Syntax 3 §4.3.3, §4.3.12).

- **tsv**: `(a: 1.0.0px)` is kept.
- **prettier**: `@media (a: 1.0.0px)` → `(a: 10px)`; `@supports (a: 1.0.0px)` → `(a: 1.0px)`
  → `(a: 1px)`.

A number behind two hyphens, which start an ident or continue a unit (§4.3.9), keeps its bytes too:
`(a: --.50)` is the ident `--` and the number `.50`. Prettier keeps `--.50` and `1px--.50` under
`@supports` and `@import`'s `supports()` and normalizes them under `@media` and `@custom-media`
(`(a: --0.5)`, the ident `--0` and `.5`); behind an odd run of three or more it normalizes under all
four (`---.50` → `---0.5`). In `1px--1.50` the normal form would change no token (the unit is `px--1` either way); it
keeps its bytes by the one rule.

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules)
("Number abutting a number in a prelude").
