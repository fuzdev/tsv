# Number abutting an escape

An escape is ident content, and a hex escape's terminator — one whitespace character — belongs
to the escape (CSS Syntax 3 §4.3.7). So in `\31 .50px` the space separates nothing: the value is
the ident `1` and the dimension `.50px`, two tokens with nothing between them. A leading zero
would be the ident's next character (`\31 0.5px` is the ident `10` and the dimension `.5px`).

- **tsv**: a number directly behind an escape that ends an ident, or behind its terminator, keeps
  the bytes the author wrote. A digit or a `-` there is the ident's own next character
  (`\31 -1.0` is the ident `1-1` and the number `.0`), so those numbers keep theirs too. The name
  takes the rule of a plain one (`x2.50px`), so a number whose canonical form would change no
  token keeps its bytes as well (`\31 2.50px`), and so does a unit that is part of the name
  (`\31 2PX` is the ident `12PX`).
- **prettier**: normalizes the number, `\31 .50px` → `\31 0.5px`. It keeps the unterminated
  spelling (`\31.50px`), as tsv does, and separates `\,` from what follows (`\,.50px` →
  `\, 0.5px`).

The controls are numbers that stand alone and normalize: behind the whitespace *after* a
terminator (`\31  .50px`), which prettier collapses into the terminator
([escaped_hex_separator](../../escaped_hex_separator_prettier_divergence/)); behind a space after
a name that takes no terminator (`\31 b .50px`, `\\31 .50px`, `\, .50px`); and behind a `+`,
which is no ident content.

See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Number abutting an escape").
