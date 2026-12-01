# C1 control behind an at-rule's name

A C1 control (U+0080–U+009F) is no identifier character to `parseCss`, whose names take code points
from U+00A0 up, so one glued to an at-rule's name ends the name and opens the prelude:
`@media<NEL> (a)` is `@media` with the prelude `<NEL> (a)`.

- **tsv**: prints the prelude behind the one space every prelude takes (`@media <NEL> (a)`).
- **prettier**: reads the character as the name's and keeps it glued (`@media<NEL> (a)`).

Behind a space the two agree ([prelude_c1_control](../prelude_c1_control/)).

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules)
("C1 control behind an at-rule's name").
