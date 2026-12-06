# computed_key_bracket_colon_own_line_block_comment_prettier_divergence

An own-line **block** comment in a computed member key's `]`→`:` gap
(`[x]⏎/* c */⏎: number;`), in an interface and a type literal. A single-line
block forces nothing, and a comment in this gap trails the `]` (a trailing
position), so tsv collapses the authored breaks and keeps the comment inline in
its authored syntactic slot (`[x] /* c */: number;` — the form its inline
sibling [computed_key_bracket_comment](../computed_key_bracket_comment_prettier_divergence/)
pins) — one pass, runs in order and each comment distinct.

Prettier **relocates** the comment into the brackets, trailing the key
expression (`[x /* c */]: number;`), from the inline authoring in one pass
(`output_prettier.svelte`, the same move the inline sibling pins); from the
own-line authoring it takes two passes: pass 1 crosses the `:` and hangs the value
(`[x]: /* c */⏎number;`), and pass 2 collapses a lone comment there, past the `:`
(`[x]: /* c */ number;`), while it moves a two-comment run inside the brackets — a
fixed point no single form holds, so the chain is pinned whole. The in-bracket
form is dual-stable — tsv preserves a comment *authored* inside the brackets.

- `unformatted_ours_own_line.svelte` — the own-line authoring: tsv normalizes
  it to input; prettier's chain lands on the mix above instead.
- `audit_signature_own_line.txt` — prettier's two-pass chain from that
  authoring.
- `variant_own_line.svelte` — the in-bracket form, dual-stable.
- `unformatted_ours_compact.svelte` — the glued spelling (`[x]/* c */:number`):
  tsv normalizes it to input; prettier lands in-bracket.

The same-shape gap at the other computed-key hosts: object literal
([computed_key_bracket_colon_own_line_block_comment](../../../expressions/objects/computed_key_bracket_colon_own_line_block_comment_prettier_divergence/)),
class `]`→`=`
([computed_key_bracket_own_line_block_comment](../../../statements/class/computed_key_bracket_own_line_block_comment_prettier_divergence/)),
destructuring pattern
([computed_key_bracket_colon_own_line_block_comment](../../../expressions/destructuring/computed_key_bracket_colon_own_line_block_comment_prettier_divergence/))
— prettier hangs the value at those hosts, where here it converges on the
in-bracket relocation like its index-signature and mapped-type neighbours
([index_signature_bracket_colon_own_line_block_comment](../index_signature_bracket_colon_own_line_block_comment_prettier_divergence/),
[mapped_bracket_colon_comment](../../mapped_bracket_colon_comment_prettier_divergence/)).

See [conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md)
§Comment relocation.
