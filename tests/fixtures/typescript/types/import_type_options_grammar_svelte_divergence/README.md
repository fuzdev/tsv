# Import type options: tsc's attributes object, nothing wider — Svelte divergence

An import type's second argument is not an expression. tsc's `parseImportType` reads a `,`,
then `{`, then the `with` (or `assert`) keyword, `:`, an import-attributes object, an
optional `,`, and `}` — and the `)` must follow at once. tsv reads the same shape: one
`with` / `assert` key, written as the bare word, whose value is an object of `key: value`
attributes (a key is any IdentifierName, keywords included, or a string), with an optional
trailing comma inside either object (`unformatted_trailing_comma`, which both formatters print
without it).

Everything else rejects (`input_invalid_*`), as tsc and prettier (whose `typescript` parser is
tsc's) reject it: a sequence of arguments, a second object, a trailing comma after the object, a
bare expression, an object with no key, another key, a quoted, escaped or computed `with` or
`assert`, a `with` method, an extra property, a non-object or parenthesized `with` value, a
numeric attribute key, and a spread, shorthand, computed or method attribute. Read as an
expression, several of these printed as a different text: `import('./a', b, c)` as the sequence
`import('./a', (b, c))`, and `{ 'with': {} }` unquoted and `{ with: ({}) }` unwrapped as
`{ with: {} }`, which tsc accepts.

The divergence is the options argument itself: the canonical parser rejects import-type
options outright, so `expected_svelte.json` is the parse-failure marker, as in
[dynamic_attributes](../../modules/imports/dynamic_attributes_svelte_divergence/).

See [conformance_svelte_ts.md](../../../../../docs/conformance_svelte_ts.md) §TypeScript Corrections.
