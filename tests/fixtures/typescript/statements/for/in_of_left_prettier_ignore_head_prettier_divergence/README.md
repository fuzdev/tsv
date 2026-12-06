# in_of_left_prettier_ignore_head_prettier_divergence

A for-in / for-of header's **left clause**, frozen by an own-line directive in the `(`→left
gap. The slice is the left's own node span, so the `in` / `of` keyword and the iterable stay
parent-owned and normalize:

```ts
for (
	// prettier-ignore
	const  xxx
		of
		yyy
) {
	fn();
}
```

Prettier **relocates** the directive flush against the `(`
(`for (// prettier-ignore⏎const  xxx of yyy)`), a placement tsv never writes. It honors the
freeze for a declaration left and a pattern left (`[ aaa , bbb ]`) alike, so only the
relocation differs.

The header's own broken layout — binding, keyword and iterable each on their own line — is the
standing for-in/for-of line-comment layout, shared with
[of_in_keyword_binding_line_comment](../of_in_keyword_binding_line_comment_prettier_divergence/).
**Both spellings** hold the header open, unlike an ordinary block comment, which still rides
inline: the directive's own line is what makes it honored, so the inline layout would glue it
to the following token and the freeze would be lost on the second pass.

That placement rule holds in the keyword→binding gap too, where nothing freezes today — the
last case pins the layout. (Prettier freezes the binding there, but only by relocating the
directive up beside `const`, the placement tsv treats as inert. That form is not its own
fixed point either: its second pass joins the binding onto the directive's line
(`for (const /* prettier-ignore */ [aaa, bbb] of yyy)`), pinned by `audit_signature.txt`.)

The C-style `for` clauses are the ordinary sibling
[clauses_prettier_ignore_head](../clauses_prettier_ignore_head/); the declaration-init
form is [init_declaration_prettier_ignore_head](../init_declaration_prettier_ignore_head/).

## Reason

tsv never relocates a directive — the placement the author wrote is the placement that decides
the freeze; ◆comment_preservation. See
[conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
