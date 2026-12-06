# expr_trailing_line_prettier_divergence

The line-comment counterpart of [expr_trailing](./../expr_trailing_prettier_divergence/):
prettier drops trailing comments in template expressions; tsv preserves them. Because a
`//` line comment runs to end of line, the closing `}` cannot follow it on the same line —
it would be swallowed on reparse — so tsv keeps the comment trailing the expression and
moves `}` to its own line.

tsv:

```svelte
{foo // c
}
```

Prettier: `{foo}` (comment stripped).

The one position where prettier keeps the comment is `<svelte:element this={}>` /
`<svelte:component this={}>`, where it moves it **out of the braces** onto its own line in the
attribute list (`this={tag}⏎\t// c`) — the comment survives but does not trail the expression.

The closing brace stays in JS/expression context here, so the comment cannot be deferred
past `}` (the way a trailing line comment is in a TypeScript statement, via `lineSuffix`):
text after `}` is Svelte template **text**, so `{foo} // c` would render the literal
`// c` on the page. Keeping `}` on the next line is the only placement that both preserves
the comment and stays idempotent.

Affected contexts mirror the block-comment sibling, plus the buffer-printed tags:
`{expr}`, `{@html}`, `{@render}`, `{@debug}`, `{@const}`, `{#if}` / `{:else if}`,
`{#each}` (collection and key), `{#await}`, `{#key}`, `{...spread}`, `bind:value={}`,
`{@attach}`, `data-attr={}`, `on:event={}`, `class:name={}`, `use:action={}`,
`<svelte:element this={}>`, `<svelte:component this={}>`.

A `this={}` line comment also expands its element (the `//` forces the attribute to break,
so the attributes can no longer sit on the tag's own line) — prettier expands it the same
way, as it does for the positions in [expr_special_this](../expr_special_this/). The
same holds one level in for an `{#each}` **key**: the comment forces the key's own parens open
(`(⏎\titem.id // c⏎)}`), whatever the key is, as it would an `if (⏎…⏎)` test's — and a broken
head expands the whole construct, so the body and `{/each}` drop to their own lines exactly as
they do when the *collection* carries the comment. The two `{#each}` cases here are that one rule asked twice
([each/key_long](../../../blocks/each/key_long_prettier_divergence/)).

`{@const x = value // c}` drops the comment like the rest — and this is the one case
where prettier's output is additionally **corrupt**: it emits an unmatched paren, relocating the
comment past the tag (`{@const y = it)} // c`). The committed `output_prettier.svelte` records
those bytes verbatim; they do not reparse, so prettier cannot re-format its own output and the
fixture has no stable prettier oracle.

## Reason

◆content_preservation ◆prettier_bug — user comments are valuable and shouldn't be silently removed. The comments are
syntactically valid in these positions. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy);
cataloged in [conformance_prettier_svelte.md §Svelte: Attributes](../../../../../../docs/conformance_prettier_svelte.md#svelte-attributes).

## Related

- [expr_trailing](./../expr_trailing_prettier_divergence/) — same divergence for block comments (inline, single-line)
- [debug_comment](../../../tags/debug/debug_comment_prettier_divergence/) — same pattern for `{@debug}`
