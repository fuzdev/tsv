# Divergence: `enum` / `namespace` head→body `{` own-line block, relocated into the body

An **own-line** single-line block comment in an `enum` or `namespace` head→body-`{` gap
(`enum A⏎/* c */⏎{ X, Y }`). A single-line block forces nothing and the comment trails the
head, so tsv collapses the authored breaks to the inline form both formatters hold stable
(`enum A /* c */ {`), in one pass.

Prettier moves the comment into the body instead, ahead of the first member
(`enum A {⏎/* c */⏎X,` — `variant_own_line`, a form both formatters keep, since tsv keeps
a comment authored there). The comment changes syntactic position, so tsv keeps it in the
gap the author wrote it in.

The other constructs in this gap are pinned separately: a class and an interface, where
prettier moves the comment into the body the same way, and a function declaration and class
method, where it relocates it before the parameter list
([relocated](../declaration_head_body_own_line_block_relocated_prettier_divergence/)); and a
function expression and object method, where it **keeps** the break as its fixed point
([break_kept](../declaration_head_body_own_line_block_break_kept_prettier_divergence/)).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
