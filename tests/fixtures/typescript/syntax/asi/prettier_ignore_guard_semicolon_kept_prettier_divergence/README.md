# prettier_ignore_guard_semicolon_kept_prettier_divergence

A comment between a frozen construct and the `;` below it, where the comment is not a directive for
what follows: a directive under a body that a clause follows (`do … while`, an `else` past a label's
or a loop's body), or a plain comment under a class property.

tsv: keeps the comment and the `;` where the author wrote them. The frozen construct runs to its `;`.
Prettier: ends the frozen construct at its code and moves the `;` up. The comment then prints below
it, and a directive ahead of a `while` moves into the condition, where it freezes it. Ahead of an
`else` the directive freezes the whole `if` there, so the authored form stands in both.

A directive on a line of its own ahead of the next statement or class member is the other case, and
belongs to that one
([body](../prettier_ignore_guard_semicolon_body/),
[class property](../prettier_ignore_guard_semicolon_class_property/)).

## Reason

◆comment_preservation. A comment is content, so a frozen construct holds the one the author wrote
inside it
([prettier_ignore_semicolon_detached_comment](../prettier_ignore_semicolon_detached_comment_prettier_divergence/)).

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
