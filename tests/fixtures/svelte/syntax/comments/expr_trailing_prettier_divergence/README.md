# expr_trailing_prettier_divergence

Prettier drops trailing comments in template expressions. tsv preserves them.

tsv: `{#if condition /* c */}` (preserved)
Prettier: `{#if condition}` (comment stripped)

Affected contexts: `{expr}`, `{@html}`, `{@render}`, `{@const}`, `{#if}`, `{:else if}`, `{#each}` (collection and key), `{#await}`, `{#key}`, `{...spread}`, `bind:value={}`, `{@attach}`, `data-attr={}`, `on:event={}`, `class:name={}`, `use:action={}`, `style:prop={}`, `transition:fn={}`, `animate:fn={}`, `let:name={}`, `<svelte:element this={}>`, `<svelte:component this={}>`.

The two `this={}` bindings are the same `{…}` value as any other attribute's, even though
Svelte's AST holds their expression bare (no `ExpressionTag` around it) — see
[expr_special_this](../expr_special_this/) for the leading/interior positions, which both
formatters preserve. They are also the one position where prettier keeps a trailing comment: it
moves it **out of the braces** into the attribute list (`this={tag} /* c */`), so the comment
survives detached from the expression.

`{@const x = value /* c */}` is the one case where prettier's output is **corrupt**: it emits an
unmatched paren (`{@const x = expr) /* c */}`). The committed `output_prettier.svelte` records
those bytes verbatim; they do not reparse, so prettier cannot re-format its own output and the
fixture has no stable prettier oracle.

## Reason

◆content_preservation ◆prettier_bug — user comments are valuable and shouldn't be silently removed. The comments are syntactically valid
in these positions. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy);
cataloged in [conformance_prettier_svelte.md §Svelte: Attributes](../../../../../../docs/conformance_prettier_svelte.md#svelte-attributes).

## Related

- [debug_comment](../../../tags/debug/debug_comment_prettier_divergence/) — same pattern for `{@debug}`
