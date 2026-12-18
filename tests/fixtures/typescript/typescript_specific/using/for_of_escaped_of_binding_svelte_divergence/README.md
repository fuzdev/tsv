# A `using` binding named `of` in a for-of head — Svelte Divergence

`for (using o\u{66} of y)`: a `using` declaration in a for-of head whose binding is the
identifier `of`, written escaped. The proposal's `[lookahead ≠ using of]` on the for-of
`ForDeclaration` makes the decoded spelling, `for (using of of y)`, the for-of over the
identifier `using` instead — and that reading's right-hand side cannot start with `of`,
so every parser rejects it (the sibling
[for_head_c_style_of_binding](../for_head_c_style_of_binding_svelte_divergence/) pins
that rejection). An escaped `of` matches no terminal, so the escaped spelling passes the
lookahead and stays a declaration.

So the formatter must never print this binding decoded. tsv prints it as `o\u{66}` —
prettier's spelling (`src/language-js/print/identifier.js`): the first character, then
the last code point as a braced escape — whatever escape the author wrote
(`unformatted_escape_spellings`). `await using` has no for-of-over-an-identifier reading
(`for (await using of of y)` is a declaration of `of`), so its binding prints decoded,
as prettier prints it.

## Why tsv Differs

The parse divergence is the one every `using` fixture carries: Svelte's acorn, at the
oracle's `ecmaVersion: 2025` pin, does not read `using` declarations, so
`expected_svelte.json` is the error marker. See
[basic](../basic_svelte_divergence/) and
[conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections).

The fixture is a plain `<script>`: prettier's `typescript` parser (which prettier-plugin-svelte
uses for `lang="ts"`) rejects every escaped spelling here with tsc's "Keywords cannot
contain escape characters", reading the escaped `of` as the for-of keyword. Its `babel`
parser follows the proposal and formats them.
