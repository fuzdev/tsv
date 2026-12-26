# prettier_ignore_guard_semicolon_same_line_prettier_divergence

A directive that shares its line with nothing but a `;` that prints nothing:

```
/* prettier-ignore */ ;[a,   b].forEach(fn)
```

tsv puts the directive on a line of its own and freezes the statement after it. Prettier freezes the
statement too, with the directive glued ahead of it:

```
// tsv                          // prettier
/* prettier-ignore */           /* prettier-ignore */ [a,   b].forEach(fn);
[a,   b].forEach(fn);
```

A directive glued ahead of a statement is inert in tsv, so prettier's form would lose the freeze on
the next pass (`divergent_variant_glued.svelte`, which tsv reformats).

Behind the `;` (`; // prettier-ignore`), the directive trails the statement above it in both
formatters, and first in a list it stands on its own line and freezes the statement below in both
([prettier_ignore_guard_semicolon](../prettier_ignore_guard_semicolon/)). Three positions differ:

- Below a comment on a line of its own, tsv leaves the directive on the next line, where it freezes
  the statement below. Prettier moves it past the comment onto the statement above
  (`fn(a); // prettier-ignore`) and freezes that one.
- Behind a statement whose line a `//` already ends (`fn(a); // c2⏎; // prettier-ignore`), both print
  the directive on the next line. tsv freezes the statement below it, which the next pass would
  freeze anyway; prettier formats that statement first.
- First after a `case` label, tsv does the same as first in any other list. Prettier moves the
  directive onto the label's line (`case 1: // prettier-ignore`) and freezes nothing.

A comment ahead of a `;` of its own, with the directive on the line below (`/* c5 */ ;⏎// prettier-ignore⏎;[a,   b]`),
is glued to the directive by prettier (`/* c5 */ // prettier-ignore`). tsv leaves each on the line the
author gave it.

A comment that keeps the directive's line (`/* c6 */ /* prettier-ignore */ ;[a,   b]`) leaves it
inert in tsv, so that statement is formatted; prettier freezes it.

## Reason

◆design_choice: a directive freezes the construct that follows it only when it is alone on its
line. See
[conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
