# tag_member_after_call_line_comment_prettier_divergence

A line comment between a call and the member behind it, where that member is the tag of a
tagged template (`` fn() // c1⏎.tag`x` ``).

- **tsv**: breaks the chain at the member and indents it, the comment where the author wrote it:
  the layout of a called member there (`fn() // c1⏎.tag()`).
- **Prettier**: keeps the comment there too, with the member at the statement's own indent, and
  breaks after `=` when the chain is under a prefix operator or more follows the template, and it opens
  the first argument list of a curried head (`fn(⏎d⏎)()`).

## Reason

◆comment_preservation: the comment stays where it was written. ◆design_choice for the layout: the
chain indents its continuation wherever a comment breaks it.

A member that ends its statement collapses onto the call's line instead, the comment trailing
the statement (`fn().tag; // c1`, pinned by
[trailing_member_after_call_comment](../../calls/chained/trailing_member_after_call_comment_prettier_divergence/)).
That is lossless because the statement prints nothing behind the member. A tag has its template
behind it, so the collapse would carry the comment past `.tag` to a place between the tag and the
template, and push the template to a line of its own.

A comment the author wrote behind the tag stays there. A comment behind a member ahead
of the tag already takes this layout.

See [conformance_prettier_ts_comments.md §Comment normalization (stable quirks)](../../../../../../docs/conformance_prettier_ts_comments.md#comment-normalization-stable-quirks),
[conformance_prettier.md §Uniform Forced-Continuation Indent](../../../../../../docs/conformance_prettier.md#uniform-forced-continuation-indent)
and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
