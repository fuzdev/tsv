# prettier_ignore_guard_semicolon_prologue_prettier_divergence

A `;` prints nothing, so a `prettier-ignore` above one freezes the statement after it
([prettier_ignore_guard_semicolon](../prettier_ignore_guard_semicolon/)). A string statement
where a directive prologue is still open is the exception. The `;` is what keeps the string an
ordinary expression:

```
// prettier-ignore
;'use   strict'
```

tsv prints the string in parentheses, as it does with no directive above it, and freezes nothing:

```
// prettier-ignore
('use   strict');
```

Prettier freezes the bare string and drops the `;`, which makes the string a directive
(`variant_directive.svelte`, stable in both formatters as the different program it is). The order
of the `;` and the comment does not matter (`unformatted_ours_guard.svelte`,
`unformatted_ours_semicolon_above.svelte`), and neither does a directive that trails the string
instead (`;'use   strict'; // prettier-ignore`).

Where no prologue is open (past an ordinary statement, in a plain block) and for a string already
in parentheses, the frozen string stays an expression, and both formatters freeze it.

## Reason

◆prettier_bug: the output is a different program. See
[conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
