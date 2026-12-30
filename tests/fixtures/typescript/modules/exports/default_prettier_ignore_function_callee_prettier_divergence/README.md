# Frozen default export opening on a called `function`

A `// prettier-ignore` inside the pair of an `export default` value freezes the value, and the
frozen text prints as written. When that text opens on a called or tagging `function` the pair
stays: bare, `export default function  () {}()` is a function declaration with a stray `()`
behind it.

tsv: `export default⏎\t// prettier-ignore⏎\t(function  () {}());`, the directive hung after the
keyword as at any frozen default export, and the author's pair around it moved onto the value
(`unformatted_ours_shell` → `input`)
Prettier: drops the pair (`export default // prettier-ignore⏎function  () {}();`), and no parser
reads its output

## Reason

◆prettier_bug. The statement form is
[expression_statement_prettier_ignore_function_callee](../../../statements/expression_statement_prettier_ignore_function_callee_prettier_divergence/):
the pair is the position's, so it stands outside the frozen
text.

See
[conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
