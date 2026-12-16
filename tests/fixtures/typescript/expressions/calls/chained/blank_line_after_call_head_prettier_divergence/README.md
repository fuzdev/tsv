# blank_line_after_call_head_prettier_divergence

A blank line between a breaking chain's head call and its first link: tsv keeps it, as it
keeps one after every other head; prettier drops it after a head that is a bare call.

- **tsv**: `const a = fn()⏎⏎\t.b((x) => x)⏎\t.c((y) => y)⏎\t.d();`
- **Prettier**: `const a = fn()⏎\t.b((x) => x)⏎\t.c((y) => y)⏎\t.d();`

Prettier's `printMemberChain` computes a link's trailing blank line
(`shouldInsertEmptyLineAfter`) only for a call whose callee is a member or a call; the head
call is printed whole, so it never carries one, and the blank before the first indented
group (`shouldHaveEmptyLineBeforeIndent`) is asked only of a head that is not a call. So the
blank goes after `fn()`, `fn!()`, `fn<T>()` and `fn?.()` — above an own-line comment too —
and stays after `fn()()`, `new A()` and `a.fn()`, the controls at the end of the fixture,
where both formatters keep it.

The fixture pins the declarator, the statement, an assignment, an argument of an argument, a
property, a return and a Svelte template expression; then the blank above an own-line `//`,
an own-line block before a `.`, and an own-line block before a `[0]` — the last also a
divergence of its own (the comment keeps its line before the `[`, where prettier moves it
into the brackets and, on its second pass, glues it before them, pinned by
`audit_signature.txt`).

## Reason

Design choice: a blank line between two links of a chain is the author's, and the head being
a bare call is an artifact of how prettier walks the chain, not a reason to read it
differently — every head answers the same way.

See [conformance_prettier_ts.md §TypeScript](../../../../../../../docs/conformance_prettier_ts.md#typescript) (Blank line after a member chain's head call) and, for the `[0]` cell,
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
