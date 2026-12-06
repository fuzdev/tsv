# heritage_keyword_own_line_block_comment_prettier_divergence

A single-line block comment after a heritage keyword (a class `extends`/`implements`
or an interface `extends`) collapses to the inline form (`class P extends /* a */ Q`)
— whether authored glued, trailing the keyword, or on its own line. The own-line
authoring (`extends⏎/* a */⏎Q`, `unformatted_ours_own_line.svelte`) is what tsv
normalizes here.

- **tsv** collapses to `class P extends /* a */ Q {}` — the comment stays after the
  keyword, on the heritage type, in one pass.
- **Prettier**, at a class `extends`, keeps the comment on its **own line before** the
  keyword (`class P⏎/* a */⏎extends Q {}`) — stable in one pass; it relocates the
  comment across the keyword but, unlike the other relocation gaps, does *not* inline
  it. At class `implements` and interface `extends` it takes two passes: first it keeps
  the comment after the keyword and drops the type flush below
  (`class R implements /* b */⏎S {}`), then it moves the comment inline before the
  keyword (`class R /* b */ implements S {}`), pinned by `audit_signature_own_line.txt`.

Heritage is the odd one out among the relocation gaps: the other gaps
(predicate `is`, conditional `extends`, type-param `extends`/`=`, indexed access)
reach an *inline* relocated form (`A /* c */[K]`) over two passes, but at a class
`extends` Prettier keeps the heritage comment broken onto its own line — in one pass,
stably; at `implements` and interface `extends` it reaches the inline relocated form
over two passes, like the other gaps. Prettier's stable form
(`class P⏎/* a */⏎extends Q`) is **not** dual-stable: tsv re-collapses it to a
*third* form (`class P /* a */ extends Q` — comment before the keyword, inline).
Those three distinct stable forms (input, Prettier's `V`, and tsv's `ours(V)`) are
pinned by `divergent_variant_own_line.svelte` — a `divergent_variant_*` form asserting
`prettier(V) == V` while `ours(V)` settles on a distinct third stable form. Per
[Comment Position Philosophy](../../../../../docs/conformance_prettier.md#comment-position-philosophy),
tsv keeps the comment where the author wrote it relative to the heritage type. Only a
**line** comment
([extends_keyword_line_comment](../extends_keyword_line_comment_prettier_divergence/))
or an **own-line multiline** block comment still hangs the heritage type on its own line (a glued multiline block collapses inline).
Covers class `extends`, class `implements`, and interface `extends`.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
