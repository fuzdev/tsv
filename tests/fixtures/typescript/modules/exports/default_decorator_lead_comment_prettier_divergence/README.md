# Divergence: `export default`→first-decorator glued comment (decorator layout)

A block comment **glued to the first decorator** of a decorated default-exported class
(`export default⏎/* c */ @dec⏎class {}`). Both formatters keep the comment glued to `@dec`;
they differ on the layout around it.

```ts
// tsv (the comment-free layout)   // prettier (one line)
export default                     export default /* c */ @dec class {}
/* c */ @dec
class {}
```

Without the comment both formatters print the decorator on its own line
(`export default⏎@dec⏎class {}`). Prettier drops that break when a comment leads `@dec` and
joins the whole export onto one line; tsv keeps the layout the comment-free class takes, so a
comment never changes where the decorator list breaks.

The complementary authoring is preserved just as faithfully: a comment the author left on its
own line after the keyword (`export default /* c */⏎@dec`) is *not* glued, so it is not owned,
and the keyword→decorator gap emits it there — see the sibling
[default_keyword_decorator_comment](../default_keyword_decorator_comment_prettier_divergence/),
which is the gap on the *other* side of `default`.

**Why this fixture exists:** tsv **dropped** this comment outright. Ownership takes a comment out
of the positional model — every gap emitter correctly skips it, because the owning node is
supposed to print it — but the decorated-`export default` path builds the class expression
directly rather than through `build_expression_doc`, so nothing claimed it. It is the
owned-comment hazard in tsv's own words: *an owned comment nothing prints is a dropped comment*.
The fix claims it on this seam (`prepend_owned_leading_comment_at`), exactly as the
arrow-reassembly paths do.

## Reason

◆design_choice (consistency). See
[conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript)
("Export-default decorated class, comment leading the first decorator").
