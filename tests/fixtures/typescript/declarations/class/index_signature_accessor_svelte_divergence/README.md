# `accessor` on a class index signature (`accessor [x: string]: T`) — Svelte Divergence

`accessor` makes a class **field** an auto-accessor; an index signature is not a
field, and `readonly` and `static` are the only modifiers one takes.

**tsv** rejects (`'accessor' modifier cannot appear on an index signature`), the
message prettier reports. tsc's parser accepts and its checker reports the
modifier (TS1071), so the reject-vs-defer line alone would defer it.

## Why tsv Differs

**acorn-typescript accepts**, keeping the keyword as `"accessor": true` on the
`TSIndexSignature`. tsv's wire has no `accessor` key on an index signature, and
only input tsc's checker and prettier both refuse would need one, so tsv rejects
rather than widen the wire — the call it makes for `accessor` on a method
([statements/class/accessor_method](../../../statements/class/accessor_method_svelte_divergence/)).
The other method-only words acorn and prettier both reject here, as tsv does:
`async`, `*`, `get` / `set` (the `input_invalid_*` cases of
[index_signature_modifier](../index_signature_modifier/)).

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections).
