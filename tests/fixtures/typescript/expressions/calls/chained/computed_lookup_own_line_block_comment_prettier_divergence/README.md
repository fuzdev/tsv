# computed_lookup_own_line_block_comment_prettier_divergence

An own-line block comment before a computed lookup INSIDE a member chain — a member or a call
follows the lookup. The comment keeps its line before the `[`, the sanctioned answer for the
gap at every index kind, and the lookup opens the chain group after it, as it does behind a
`//`, so the comment and the `[` take the chain's indent:

- **tsv**: `const a = fn()⏎\t/* c1 */⏎\t[0].p.m()⏎\t.n((x) => x);`
- **Prettier**: `const a = fn()[/* c1 */⏎0]⏎\t.p.m()⏎\t.n((x) => x);` on its first pass, then
  `const a = fn() /* c1 */[0]⏎\t.p.m()⏎\t.n((x) => x);` (pinned by `audit_signature.txt`)

The fixture pins a call head, an identifier head, a `this.a` head before a non-numeric
lookup, a lookup after a later call, a second lookup after a numeric one, a lookup under a
`!`, an argument of an argument, a property, a return, a member tail after the lookup (whose
value hugs its `=` as the `//` twin's does) and a Svelte template expression, then the `//`
twins of the call-head and merge cases, which print the same way; then a lookup followed only
by a call (`c17`), a merge refused past a later group (`c18`), a two-group value that hugs its
`=` (`c21`, a match), and a comment inside the
brackets, which is the lookup's own and opens no group (`c20`, whose own-line authoring the
`unformatted_ours_index_comment_own_line` variant pins). The `c12` and `c15` cases are
matches: the comment keeps an identifier head from merging with the lookup's call, as prettier
refuses the merge for a commented first link (`!hasComment(groups[1][0].node)`,
`print/member-chain.js`).

A lookup at the END of a chain — `c16`, under a `!` — lays out the same way, as
[computed_numeric_index_pre_bracket_block_comment](../../../member/computed_numeric_index_pre_bracket_block_comment_prettier_divergence/)
pins in every position.

## Reason

Per Comment Position Philosophy, the comment stays in the gap the author wrote it in, on its
own line, as at a bare object; inside a chain it is indented with the links around it.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
