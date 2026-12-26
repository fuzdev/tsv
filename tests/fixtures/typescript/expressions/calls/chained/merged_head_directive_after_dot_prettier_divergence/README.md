# merged_head_directive_after_dot_prettier_divergence

A block that spells a format-ignore directive, written behind the `.` between a head its first call
joins and that call, with the member on the same line:

```ts
this.
/* prettier-ignore */ a();
```

It freezes nothing there: the comment shares its line with the member it precedes. tsv prints it
inline, ahead of the `.`, and keeps the call on the head's line:

```ts
this /* prettier-ignore */.a();
```

Prettier breaks the call off the head, with the comment on the `.` line:

```ts
this
	/* prettier-ignore */ .a();
```

From the inline form it leaves the comment on the head's line and breaks behind it. A comment written
on the `.` line itself keeps it in both formatters (`variant_own_line`).

## Reason

◆comment_preservation. A directive holds its place behind the `.` only where it freezes the member,
on a line of its own there. Anywhere else it reads as the inline block it is, and an inline block
doesn't break the call off its head:
[merged_head_inline_block_comment](../merged_head_inline_block_comment_prettier_divergence/).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) and [conformance_prettier.md §Comment Position Philosophy](../../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
