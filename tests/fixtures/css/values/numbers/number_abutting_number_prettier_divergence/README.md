# Number abutting a number

Two numbers can stand with nothing between them: `1.0.0` is the number `1.0` and the number
`.0`, `0.0.5px` is `0.0` and the dimension `.5px`, `5e0.5` is `5e0` and `.5` (CSS Syntax 3
§4.3.3, §4.3.12). Normalizing the first one moves the boundary: `1.0` written as `1` leaves
`1.0`, one number.

- **tsv**: a number the next one abuts keeps the bytes the author wrote. So does a number
  with a `.` behind it that is no part of a number (`5.0.`), and one whose zero exponent
  stands in front of an unsigned second exponent (`5e0e1`).
- **prettier**: normalizes the number and rejoins what follows it, `0.0.5px` → `0.5px`,
  `1.0.0` → `1.0` → `1`.

No property's grammar accepts such a run, but a custom property holds any: a version
(`--a: 1.10.0`) or an address keeps its spelling. Where something ends the number first (a
space, a unit, a sign, `/`) it normalizes as everywhere else.

See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Number abutting a number").
