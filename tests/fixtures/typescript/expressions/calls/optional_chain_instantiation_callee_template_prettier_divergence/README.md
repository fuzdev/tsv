# optional_chain_instantiation_callee_template_prettier_divergence

An optional call's instantiation callee in a template expression: tsv keeps the pair it keeps in a `<script>`, and prettier strips it there.

tsv: `{(T<U>)?.(a).b}` (script and template)
Prettier: `(T<U>)?.(a).b` (script); `{T<U>?.(a).b}` (template)

## Reason

**Design choice.** Both of prettier's parsers build the same structure here — an optional call whose callee is the instantiation `T<U>`, paired or not — but they spell the call differently. prettier formats a `<script lang="ts">` body with its `typescript` parser, which builds the call as a `CallExpression` inside a `ChainExpression`, and its callee rule pairs an instantiation callee of a `CallExpression` ([optional_chain_instantiation_callee](../optional_chain_instantiation_callee/)). prettier-plugin-svelte reads a template expression with `babel-ts`, which builds an `OptionalCallExpression` instead, and that rule (`needs-parentheses.js`, the `TSInstantiationExpression` case) names `CallExpression` and `NewExpression` but not `OptionalCallExpression`, so the pair goes. The two spellings are one tree to acorn-typescript, Svelte's parser and tsv's, in a template as in a script, so tsv prints one form for both: the script's. `unformatted_ours_bare` writes every cell bare; tsv puts the pairs back, and prettier adds the script's and keeps the template's bare.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Optional call's instantiation callee in a template), and the shared frame [conformance_prettier.md](../../../../../../docs/conformance_prettier.md).
