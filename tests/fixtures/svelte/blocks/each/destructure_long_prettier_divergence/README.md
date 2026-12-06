# destructure_long_prettier_divergence

A long `{#each}` head with a destructuring pattern. tsv breaks it in this order:

1. the key opens its own parens, the pattern whole (`as { a, b }, index (⏎\ta ?? b⏎)}`);
2. where the line up to the key's `(` is itself over printWidth — or, with no key, the head — the
   pattern breaks, one entry per line, and its closer dedents to the tag's base with the index and
   key after it (`}, index (a)}`); the key opens there only if it still must;
3. where the line up to the pattern's own opening delimiter is over printWidth too, the head
   expression breaks, and the clause after it answers 1 and 2 on its own line.

Prettier keeps every one of these heads on one line (`output_prettier.svelte`).

A key that hugs (a call, `new`, a bracket literal) keeps its hug, and the line it is measured by
ends at its own opener (`(fn(`). A lone object entry with nothing in it to break (`{ a }`,
`{ ...a }`, `{ a: b }`, `{ a = 1 }`) never opens its braces: the head expression breaks, or the
clause hangs below it (`items⏎as { a }`). One that holds something to break — a nested pattern of
two entries, an object or array default — opens them ahead of what it holds, and a nested pattern is
measured on its own line once the outer one broke. A lone array element never opens its brackets, so
what it holds breaks in them (`[{⏎…⏎}]`). Inside `<pre>` the head stays on its line.

A pattern of at most two bare entries (a shorthand or a name each: `[name, value]`,
`{ name, value }`), with no key or with [key_long](../key_long_prettier_divergence/)'s plain key,
waits for a head expression that ends on its own closer (a call whose arguments can wrap, or a
bracket-delimited literal): the head expression breaks first and the pattern follows its `)` whole
(`) as [name, value], i}`). A third entry, a rename, a default, a rest, a `: T` or a comment opens
the pattern first as above, keyed or not.

`unformatted_ours_hanging.svelte` holds the heads with the head expression broken, or the key hung
off its `(`, ahead of the pattern; they converge on `input.svelte`.
`unformatted_ours_inline_body.svelte` holds every head on one line, some with a body and an
`{:else}` on the head's line, and the `<b>g</b⏎>{#each …}` sibling-`>` dangle; tsv normalizes it to
`input.svelte`. `prettier_variant_inline_body.svelte` is prettier's stable form of it: the heads and
inline bodies kept as written, and the glued `<b>` laid out block-style (`<b>⏎\tg⏎</b>{#each …}`)
where tsv dangles its closing `>` onto the head's line — see
[§Where a content-boundary dangle survives](../../../../../../docs/conformance_prettier_svelte.md#where-a-content-boundary-dangle-survives).

## Reason

◆print_width — see [conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks)
and [conformance_prettier.md §Print Width Philosophy](../../../../../../docs/conformance_prettier.md#print-width-philosophy)
for why tsv treats the width as a limit where prettier lets a block head overflow.

## Related

- [key_long](../key_long_prettier_divergence/) — the key's own parens, with no pattern
- [typed_context_destructured_long](../typed_context_destructured_long_prettier_divergence/) — a pattern with a type annotation
- [destructure_comment_long](../destructure_comment_long_prettier_divergence/) — a comment in a pattern that breaks for width
- [destructure_default_call_long](../destructure_default_call_long_prettier_divergence/) — a default that could break itself
