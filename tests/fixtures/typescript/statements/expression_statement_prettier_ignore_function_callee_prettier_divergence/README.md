# Frozen expression statement opening on `function`

A `// prettier-ignore` inside a statement's pair freezes the expression, and the frozen text
prints as written. When that text opens on `function` the pair stays: bare, the statement is a
function declaration with no name. A called or tagging function gets a pair of its own from the
printer, but frozen text has only the pairs its author wrote.

tsv: `(⏎\t// prettier-ignore⏎\tfunction  () {}()⏎);`
Prettier: `// prettier-ignore⏎function  () {}();`, which no parser reads

## Reason

◆prettier_bug. The pair is the statement's, so it stands outside the frozen text, as it does
for a frozen object or a frozen member of a function.

See
[conformance_prettier_ignore.md §Format-ignore directive](../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
