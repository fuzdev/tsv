# key_long_prettier_divergence

An `{#each}` **key** whose head exceeds printWidth. The key opens its own parens, as an
`if (⏎…⏎)` test does: the content moves to its own line one level in, the `)` drops to the tag's
base indent and the `}` follows it there (`index (⏎\tid ?? src⏎)}`). Inside, the key wraps only if
it still must, and then as the `if` twin wraps it — a chain's operands sit flush, a member chain's
segments indent. Prettier width-wraps no part of the key, so it keeps the key on the head's line
past printWidth.

Opening the key comes before breaking the head expression: the line the head expression is measured
against ends at the key's `(`. A key that cannot wrap inside its parens (a member, a template
literal) opens the same way.

The one exception is the commonest head: a head expression that ends on its own closer (a call whose
arguments can wrap, or a bracket-delimited literal), a pattern of at most two bare entries, and a
key that is a name or a member chain with no call in it, with no comment in the clause. That key is
the idiom (`as item (item.id)}`), and opening it would spend two lines on it while the long part
stays whole, so the key waits: the head expression breaks first and the clause follows its `)`
(`) as organization (organization.id)}`). A key that can break (`id ?? index`), one with a call in
it, a larger or typed pattern, or a comment in the clause opens first as above — behind a pattern of
more than two entries, the pattern breaks where the line up to the key's `(` is over width
([destructure_long](../destructure_long_prettier_divergence/)). A clause too long for the broken
head's `)` line opens behind it as well.

A key whose broken form already ends on a dedented closer — a single call / `new` / `await` of one
whose arguments wrapped, or any bracket-delimited literal — keeps its hug (`))}`) instead: it is
open already, and a second pair of closer lines would say nothing. See
[head_closer_hug_long](../../head_closer_hug_long_prettier_divergence/) for which expressions those
are.

`unformatted_ours_hanging.svelte` holds the same heads with the content hung off the `(`, and with
the head expression broken ahead of the key; they converge on `input.svelte`, where prettier puts
every head but the member chains' and the forced breaks' back on one line.

⚠️ The key is a head **because the `as` clause makes it a sibling of the head expression**.
In the degenerate no-`as` form (`{#each xs, i (key)}` — Svelte's parser accepts it, its
compiler rejects it) there is no clause, so the key is concatenated into the head
expression's own doc: a key that breaks there breaks the head group, and the tag's own `}`
is already the closer drop the rule asks for. Giving the key a second one would stack two
closer lines, so it keeps the plain hugged `)`.

`prettier_variant_inline_body.svelte` holds a body on the line of a key that breaks at any width,
which prettier keeps there; tsv expands the construct with its key.

Shapes covered: a key head at exactly 100 (stays flat, only the body expands — the middle zone) and
at 101 (the parens open); the opened line at 100 and at 101 (the chain breaks, operands flush); a
member chain (wraps on prettier's 3+-group rule, however short — prettier breaks that one too, hung
off the `(` with `))}` glued to the last segment); an operand and a template literal that break at
any width; an arrow; a conditional; a key that cannot wrap; a plain key waiting for a head call (at
100 and at 101) beside its controls (a key with a call in it, a comment in the clause, a pattern of
more than two entries); the line up to the `(` at 100 and at 101 (the head expression breaks); the
hugging keys; and the degenerate no-`as` form, whose one dangling closer is the tag's.

## Reason

See [conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks)
for the head-wrap + `}` dangle + clause-hug model this extends from the head expression to
the key, and
[conformance_prettier.md §Print Width Philosophy](../../../../../../docs/conformance_prettier.md#print-width-philosophy)
for why tsv treats the width as a limit where prettier lets a block head overflow.

## Related

- [each/long](../long_prettier_divergence/) — the same closer rule for the `{#each}` head expression, where the clause + `}` drop together
- [head_closer_hug_long](../../head_closer_hug_long_prettier_divergence/) — the hug half: which expressions end on a dedented closer, at a head and at a key
- [blocks/head_sequence_long](../../head_sequence_long_prettier_divergence/) — a **sequence** key, which opens the same parens around its own pair
- [key_comment_long](../key_comment_long_prettier_divergence/) — a comment in an opened key
- [destructure_long](../destructure_long_prettier_divergence/) — the key beside a destructuring pattern, and the pattern's own break
- [if/long](../../if/long_prettier_divergence/) · [key/long](../../key/long_prettier_divergence/) · [await/long](../../await/long_prettier_divergence/) — the same divergence per block head
