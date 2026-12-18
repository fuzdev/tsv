# An escaped type keyword as a whole type — Svelte Divergence

`type A = \u0061ny;` spells the type keyword `any` with a unicode escape. tsc's scanner reads
the escaped word as the keyword token it spells, and its parser, consuming that token as the
keyword type, raises TS1260 ("Keywords cannot contain escape characters"). acorn-typescript
accepts it, reading the escaped word as the keyword type as well.

**tsv** rejects, with tsc's message. Accepting would leave the formatter no faithful print:
prettier and tsv print identifiers decoded, and the decoded `any` is the keyword type itself,
so the escape — the one thing that made the input an error to tsc — would be gone from the
output. A rejected input has nothing to lose.

Because the canonical parser accepts the input, the rejection cannot be an `input_invalid_*`
fixture (which requires both parsers to reject). `tsv_rejects.txt` pins tsv's rejection, and
`expected_svelte.json` proves acorn-typescript still accepts. The escaped type words both
parsers reject (`this`, `void`, `null`), and the positions where an escaped keyword stays a
name (a qualified type name's head, a type query's `this`), are pinned by
[escaped_keyword](../../syntax/identifiers/escaped_keyword/).

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../docs/conformance_svelte_ts.md#typescript-corrections).
