# Parser correction: a decorated rest parameter

A rest parameter takes parameter decorators as every other parameter does —
`m(@dec ...a) {}`, `constructor(@Inject(TOKEN) ...a: T[]) {}`. tsc's parser accepts it, its
checker raises nothing under `experimentalDecorators` (TS1206 without it, as for every
parameter decorator), and prettier prints it. acorn-typescript **rejects** it ("Unexpected
token" at the `...`): its `parseBindingList` reads a rest before the decorator loop of
`parseAssignableListItem` is reached, so a decorator can never precede one.

tsv parses every shape here (`expected_ours.json`; the canonical parser errors →
`expected_svelte.json`). The wire follows the decorated siblings: the decorators sit on the
parameter's top node — here the `RestElement` — in an optional `decorators` field after
`typeAnnotation`, and the node's span starts at the `...`, past its decorators, as a
decorated identifier's or pattern's starts at its binding (acorn-typescript's
`parseAssignableListItem` takes the start after its decorator loop). The comment attachment
is the siblings' too: a comment before the `...` leads the `RestElement`.

The format side is prettier's: a decorator and its rest are one group, inline while the pair
fits and broken by a line break after the decorator, as for any decorated parameter
([parameter_own_line](../parameter_own_line/)).

`input_invalid_setter` and `input_invalid_parameter_property` stay rejected for their own
rules, as they are without the decorator: a setter takes no rest parameter, and a parameter
property cannot be a rest (tsc TS1317, a modifier before the `...`).

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections).
