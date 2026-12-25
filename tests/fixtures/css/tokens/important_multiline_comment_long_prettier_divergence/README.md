# important_multiline_comment_long_prettier_divergence

A **multi-line** comment after `!important` whose **first** line reaches the print width.

tsv: charges the comment's first line to the line it starts on — at 100 columns the value stays on the
colon's line, at 101 it breaks
Prettier: measures the comment as one string (`getStringWidth` over both lines), so it breaks the value
at 100 columns already, and sooner the longer the second line is

At 101 columns the two agree, and so they do on a short declaration: the comment's newline is not a
break of the value ahead of it, so no function opens for it and no list or row breaks.

## Reason

Print width, measured correctly: only the comment's first line is on the value's line, so only that is
charged there — the rule a comment inside a value already takes.
See [conformance_prettier_css.md §CSS: Values](../../../../../docs/conformance_prettier_css.md#css-values)
("Multi-line comment width").

## Related

- [space_separated_multiline_comment_first_line_long](../../values/lists/space_separated_multiline_comment_first_line_long_prettier_divergence/) —
  the same measure for a comment inside the value
- [function_important_long](../../values/functions/function_important_long/) — the tail with no comment
