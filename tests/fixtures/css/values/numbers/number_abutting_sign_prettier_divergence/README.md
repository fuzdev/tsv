# Number abutting a sign

A `-` is an ident code point, so behind a dimension's unit it is the unit's own next character
(CSS Syntax 3 §4.3.9): `1px-.50` is the dimension `1px-` and the number `.50`, two tokens with
nothing between them. A leading zero would be the unit's too (`1px-0.5` is `1px-0` and `.5`), a
dropped all-zero fraction takes a token with it (`1px-1.0` is `1px-1` and `.0`), and a number's
exponent is the unit's (`1px-5e0` is the one dimension with the unit `px-5e0`). A unit that
is one `e` is worse: a signed digit behind it makes it an exponent (§4.3.12), so `1e+.50` is the
dimension `1e` and the number `+.50` where `1e+0.5` is the number `1e+0` and the number `.5`. A
`.` behind a unicode range (`U+1.50`) ends no range: to the default tokenizer the pair is the ident
`U` and the number `+1.50`, and the numbers and signs behind it are kept with it.

- **tsv**: a number that stands so keeps the bytes the author wrote, its unit's case included
  (`1PX-.50`); the number ahead of it normalizes unless its own exponent is what would be read again
  (`5e0e+1px`). The unit of a run of abutting numbers is the one behind its last (`1.0.0e+.50`);
  behind a number with an exponent of its own an `e` opens none, and the number normalizes
  (`1e3e+.50`). A number behind a joined one, behind one that abuts a unit (`1px.5-.50`),
  or behind a run whose last number is a lone `.` (`1.e+.50`), may keep bytes that would have been
  safe to change (`1px-.5.50-.50`): the rule reads what it abuts. A `+` glued behind a hex escape
  signs its number and stays glued to it; the one space ahead is the escape's terminator.
- **prettier**: normalizes the number (`1px-.50` → `1px-0.5`, `1e+.50` → `1e+0.5`,
  `5e0e+1px` → `5e+1px`), and separates what follows a unicode range or a `+`.

No property's grammar accepts such a run, but a custom property holds any.

See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Number abutting a sign").
