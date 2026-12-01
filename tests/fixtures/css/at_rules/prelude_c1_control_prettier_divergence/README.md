# C1 control glued to a prelude's token

A C1 control (U+0080–U+009F) is not CSS whitespace (CSS Syntax 3 §4.2), and not JS whitespace
either, U+0085 (next line) included, so in a prelude it is text wherever it stands
([prelude_c1_control](../prelude_c1_control/)).

- **tsv**: keeps it glued to what the author glued it to (`(a)<NEL>and (b)`).
- **prettier**: separates it from a `)` or a string (`(a) <NEL>and (b)`, `@namespace a <NEL> 'b'`).

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules)
("C1 control glued to a prelude's token").
