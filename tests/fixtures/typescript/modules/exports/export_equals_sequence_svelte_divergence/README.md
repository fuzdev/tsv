# Bare comma sequence as the `export =` value — Svelte Divergence

`export = a, b;` has no TypeScript reading. tsc parses the `export =` value as an
AssignmentExpression (`parseExportAssignment`) and reports `';' expected` at the comma, and
prettier, a tsc front end, throws on it. acorn-typescript reads a full Expression there and
accepts the sequence, which `expected_svelte.json` records.

tsv rejects, as tsc does: the value is the same AssignmentExpression `export default` takes,
and a formatter that accepted the comma would print `export = (a, b);` — a valid program that
exports something the author never wrote. The parenthesized spelling parses alike everywhere
([export_equals_sequence_paren](../export_equals_sequence_paren/)). `tsv_rejects.txt` pins
tsv's own error.

See [conformance_svelte_ts.md](../../../../../../docs/conformance_svelte_ts.md) §TypeScript
Corrections (a bare comma sequence as the `export =` value).
