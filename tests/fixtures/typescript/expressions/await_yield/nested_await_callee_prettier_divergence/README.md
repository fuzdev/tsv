# nested_await_callee_prettier_divergence

An `await` whose operand is called through a parenthesized `await` (`await (await w())()`). tsv keeps the pair on the
line wherever it fits, in every position. Prettier breaks the pair open at any width, but only where no group encloses
the statement. Past the print width, a pair called with no arguments breaks open identically in both formatters. A pair
called WITH arguments past the width keeps the pair glued in tsv and breaks the argument list, as both formatters do for
the same call without the outer `await`; prettier breaks the pair instead, in every position.

- **tsv**: `await (await w())();`, the same as `const v = await (await w())();`
- **Prettier**: `await (⏎\tawait w()⏎)();` as a statement, a `return`, a `throw` or a Svelte `{…}` tag, but
  `const v = await (await w())();` on one line
- **Past the width, called with arguments**: tsv `const v = await (await w…())(⏎\ta,⏎\tb⏎);`, prettier
  `const v = await (⏎\tawait w…()⏎)(a, b);` (the `calledPastWidth` cases; the non-nested
  `const v = (await w…())(⏎\ta,⏎\tb⏎);` breaks the arguments in both)

Prettier's `printAwaitExpression` (`print/await-expression.js`) wraps an `await` that is a callee or a member object in
softlines and, to avoid printing `await (await` on one line, leaves them ungrouped when an enclosing `await` starts
with it. Ungrouped softlines join whatever group encloses the statement. At statement level none does, so they break.
In a declarator, an assignment, an argument, an arrow body or a brace-less `if` body one does, and it fits. Prettier's
own suite keeps `const a = await (await request()).json();` on one line. The member twin `await (await w()).x();`
stays on the line in both formatters, at statement level too.

## Reason

Design choice: one expression, one layout. An unrelated ancestor's group does not decide whether the pair breaks.

See [conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript) (Nested `await` callee).
