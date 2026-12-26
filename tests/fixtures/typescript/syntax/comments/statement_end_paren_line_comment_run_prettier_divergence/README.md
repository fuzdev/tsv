# statement_end_paren_line_comment_run_prettier_divergence

A `//` written inside a stripped shell at the end of a statement's value, own-line before its
`)`, and a second `//` after the `)` (`const v = b && ([1]⏎// c⏎) // e`, the
`unformatted_ours_shell` authoring) — after its `;` too (`q = a + (b⏎// c⏎); // e`), and at a class
field, whose member list places the second, whether the shell ends the value or is the whole of it.

**tsv**: keeps each comment on a line of its own, in source order:

```ts
const v = b && [1];
// c
// e
```

**Prettier**: puts both on one line (`// c // e`), so `// e` stops being a comment of its own and
becomes text of `// c` — a content loss, and idempotent on its own output, so nothing reveals
it. That welded form is a stable form of tsv's too (`variant_shell.svelte`: one comment, kept as
written).

The statement's terminator gap takes over the value's trailing run and prints `// c` past the `;`
on a line of its own; the comment written on the `)`'s line then opens a line of its own behind
it, rather than trailing the statement on the line `// c` now holds. A block written there keeps
its place behind the run the same way (`r = a + (b // c⏎) /* e */;` → `r = a + b; // c⏎/* e */`,
at `export default` too), where prettier moves it ahead of the `//`. Behind a `switch` case's
last statement that line is the case label's, where the reparse reads the comment from.

Only a run whose last comment is a `//` closes its line. One ending in a block — on a line of its
own, or spanning lines — leaves the line open, and a `//` written after the `)` joins it, as in
prettier (`q = a + (b⏎/* c */⏎); // e` → `q = a + b;⏎/* c */ // e`).

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Comment Position Philosophy and
[conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
