# prettier_ignore_guard_semicolon_comment_prettier_divergence

An own-line directive, then a `;` that prints nothing with a comment on its line:

```
fn(a);
// prettier-ignore
; // c1
[a,   b].forEach(fn)
```

Both formatters freeze the statement after the `;`. tsv keeps the two comments in authored order;
prettier trails the second one on the statement above, past the directive:

```
// tsv                          // prettier
fn(a);                          fn(a); // c1
// prettier-ignore              // prettier-ignore
// c1                           [a,   b].forEach(fn);
[a,   b].forEach(fn);
```

Both forms are stable in both formatters (`variant_reordered.svelte`).

A class property whose value's parens hold a `//` on its own line (`a = (⏎1⏎// c3⏎) /* c4 */`) keeps
its two comments in authored order the same way, on a line each: the `//` ends its line, so the
block written past the `)` opens the next.

## Reason

◆comment_preservation: authored order over the reorder, the rule
[comments_around_detached_semicolon](../../comments/comments_around_detached_semicolon_prettier_divergence/)
pins without a directive. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and
[conformance_prettier_ts_comments.md §Comment normalization (stable quirks)](../../../../../../docs/conformance_prettier_ts_comments.md#comment-normalization-stable-quirks).
