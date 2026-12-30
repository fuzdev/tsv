# Empty object literal heading an `extends` expression

`class A extends ({}).b {}` keeps a pair. Bare, tsc takes the `{}` for the class body and
rejects what follows; acorn reads it as the heritage.

tsv: `class A extends ({}.b) {}`
Prettier: `class A extends {}.b {}`, which its own TypeScript parser rejects

## Reason

◆prettier_bug. The pair stands around the whole heritage, where every other pair at this
position stands ([extends_paren_assignable](../extends_paren_assignable/)), and a pair the
author wrote around the `{}` alone moves out to it. An object with a member is read as the
heritage by every parser and stays bare in both formatters.

TypeScript only: a JS document has no such reading of the `{}`, so tsv prints `extends {}.b`
there, as prettier does.

See
[conformance_prettier_ts.md §TypeScript](../../../../../../../docs/conformance_prettier_ts.md#typescript)
(Empty object heading an `extends` expression).
