# var_comma_fallback_prettier_divergence

A `var()` fallback that is itself a comma token (`var(--a, ,)`), and one ending in an
escaped comma (`var(--b, x\,)`). tsv keeps both as written; prettier rewrites both.

tsv (`input.svelte`):

```css
color: var(--a, ,);
background: var(--b, x\,);
```

Prettier:

```css
color: var(--a, );
background: var(--b, x\);
```

## Reason

**Meaning change, then invalid output.** A `var()` fallback is everything between the first
comma and the closing paren, and its syntax allows commas (CSS Variables 1 §"Using Cascading
Variables: the `var()` notation": `var(--foo, red, blue)` falls back to `red, blue`), so
`var(--a, ,)` falls back to a lone `,` token, while `var(--a, )` falls back to nothing — a
different substitution. An escaped comma is content (CSS Syntax 3 §"Consume an escaped
code point"), so `x\,` is the single ident `x,`; prettier drops the comma behind the
escape, and the stranded `\` escapes the closing paren instead (`x\)` is the ident `x)`), so
the `var()` never closes. Its own next pass throws on the output (`Unclosed bracket`).

`unformatted_ours_compact` writes both glued (`var(--a,,)`, `var(--b,x\,)`); tsv normalizes
it to `input.svelte`, prettier lands on the same two rewrites.

See
[conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("`var()` comma fallback").
