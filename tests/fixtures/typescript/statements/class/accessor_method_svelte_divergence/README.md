# `accessor` on a class method (`accessor m() {}`) — Svelte Divergence

`accessor` is the decorators proposal's auto-accessor keyword: it turns a class
**field** into a getter/setter pair over a private slot (`accessor a = 1`). It has
no meaning on a method, getter, setter or constructor.

**tsv** rejects (`'accessor' modifier can only appear on a property declaration`),
in the words of tsc's **TS1275**, which prettier reports too.

## Why tsv Differs

**acorn-typescript accepts**, keeping the keyword as `"accessor": true` on the
`MethodDefinition`. tsv's wire and AST have no `accessor` slot on a method — and
before this reject, the formatter printed `accessor m() {}` as `m() {}`, deleting
source text.

TS1275 is raised by tsc's checker (`checkGrammarModifiers`), not its parser, so the
reject-vs-defer line alone would defer it and widen the wire with acorn's key. tsv
rejects instead: the key would exist only for input that tsc and prettier both
refuse, and keeping the method shape narrow is worth the over-rejection.

The same reject covers every spelling that reaches a method: any modifier order
(`accessor static m() {}`, `static accessor m() {}`), `get` / `set`, `async`, a
constructor, a bodiless signature. A member with no parameter list stays a field
(`accessor m;`), a line break after `accessor` ends a field named `accessor` (ASI),
and a method *named* `accessor` (`accessor() {}`) is untouched — pinned by
`tests/class_member_modifier_repeat.rs`.

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections).
