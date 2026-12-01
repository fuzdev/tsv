# prettier_ignore_asi_invented_paren_prettier_divergence

A frozen statement the author ended by ASI keeps no `;`, unless the statement after it prints a
leading `(` its source did not have: a clarity pair (`(await fn1()) || fn2()`, `(a && b) || fn2()`,
`(a as T) || b`, `(a % b) * c`), a sequence's pair, or the pair that keeps a string from reading as a
directive. Printed bare, the pair of lines is one statement, a call (`fn3( a )⏎(await fn1()) || fn2()`),
so the frozen statement takes the `;` ASI supplied. It holds for a statement in a list, the body of a
header or a label, and a `case` consequent.

Prettier prints no `;` there and its output is the call (`unformatted_ours_asi.svelte`;
`variant_call.svelte` is that output, which both formatters then keep). Where the author wrote the `;`
the two agree, so `input.svelte` is stable in both.

## Reason

A statement's terminator belongs to the printer, and the output has to read as the program it came
from.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
