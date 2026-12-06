# as_satisfies_value_own_line_block_comment_prettier_divergence

A single-line block comment in an `as`/`satisfies` cast keyword→type gap collapses to
the inline form (`x as /* a */ A`) — whether authored glued, trailing the keyword, or
on its own line. The own-line authoring (`x as⏎/* a */⏎A`,
`prettier_variant_own_line.svelte`) is what tsv normalizes here.

- **tsv** collapses to `const a = x as /* a */ A` — the comment stays after the
  keyword, on the cast type, in one pass.
- **Prettier** keeps the own-line authoring as written, a stable form of its own
  (`prettier_variant_own_line.svelte`).

`variant_own_line.svelte` — the comment written before the keyword
(`x /* a */ as A`) — is stable in both formatters.

Block comments inline losslessly, so neither formatter wraps; they differ only on
whether the own-line authoring collapses. Per
[Comment Position Philosophy](../../../../../docs/conformance_prettier.md#comment-position-philosophy),
tsv keeps the comment where the author wrote it relative to the cast type. Only a
**line** comment
([as_satisfies_value_line_comment](../as_satisfies_value_line_comment_prettier_divergence/) —
prettier floats it past the statement `;`) or an **own-line multiline** block
comment still hangs the cast type on its own line (a glued multiline block
collapses inline).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
