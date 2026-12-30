# `import.meta` heading a `new` callee, in TypeScript

`new (import.meta.A)()` keeps its pair in a TypeScript file. tsc reads an `import` directly
behind `new` as an `import(…)` call and reports `new import.meta.A()` (TS1109), as does
prettier's TypeScript parser.

tsv: `new (import.meta.A)()`
Prettier: `new import.meta.A()`, which its own next pass rejects

## Reason

◆prettier_bug ◆parser_compat. The pair stands around the whole callee, where an `import(…)` in a callee
puts it ([import_call_callee_parens_ts](../import_call_callee_parens_ts/)). In JS the bare
form is legal and acorn reads it, so both formatters print it bare
([new](../../misc/meta_property/new/)). `new.target` is no such head: every parser reads
`new new.target()`.

See
[conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript)
(`new` callee headed by `import.meta`).
