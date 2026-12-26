# Sealed optional-chain non-null, line comment before the `!`

The required-paren sibling of
[grouped_operand_member_line_comment](../../non_null/grouped_operand_member_line_comment_prettier_divergence/),
at the three positions a sealed optional chain never reaches through the member
chain: a `new` callee, a template tag, and the callee of a call that heads no member
chain. The parens are required at each — the bare `new a?.b!()` / `` a?.b!`tpl` ``
are syntax errors, and `a?.b()!()` continues the chain the parens end — see
[optional_paren_non_null_new_callee](../optional_paren_non_null_new_callee/),
[optional_paren_non_null_tag_boundary](../optional_paren_non_null_tag_boundary/) and
[optional_paren_non_null_call](../optional_paren_non_null_call/).
The member-access position reaches the same gap through the chain printer (the
sealed parenthesized base); the assignment hugs the shell (`const m = (`), whose
break is the comment's, not the operator's.

- **tsv**: keeps the comment inside the parens where the author wrote it,
  forcing the multiline paren layout — the same shape the chain path already
  produces for `(x + y // c)!.foo`.
- **prettier**: relocates the comment outside, after `)!`, leaving the call
  arguments (`()`) and the template (`` `tpl` ``) stranded on the next line.

A line comment can't trail inline before `)` (the `//` would swallow it), so
unlike the block-comment case — which stays inline and matches prettier, see
[optional_paren_non_null_sealed_comment](../optional_paren_non_null_sealed_comment/)
— it forces the operand onto its own line.

The last case adds a **multi-line block the base OWNS** to the same pair. That is the
one authoring in this family where the pair prints its BROKEN body — a second rendering
of the same operand, chosen because the trailing gap holds the `//` — so it is the cell
that says the owned comment reaches *both* renderings. Its sibling claim, that the
operand stays flat under such a comment, is
[required_pair_multiline_leading_comment](../../../syntax/comments/required_pair_multiline_leading_comment_prettier_divergence/).

Reason: comment preservation. See
[conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md)
§Comment relocation (Non-null grouped operand) and
[conformance_prettier.md](../../../../../../docs/conformance_prettier.md)
§Comment Position Philosophy.
