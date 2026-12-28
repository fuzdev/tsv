# prettier_ignore_trailing_inert_prettier_divergence

A CSS directive trailing a declaration's `;` or a rule's `}` — at the top level or nested in an
at-rule, alone or two in a row — is **inert**: the next declaration or rule formats normally.

Prettier honors it: its CSS printer freezes any node whose previous sibling is a `prettier-ignore`
comment, wherever that comment sits on its line, so it freezes the declaration or rule that follows.
`prettier_variant_frozen.svelte` holds that form, which prettier keeps and tsv normalizes to
`input.svelte`. The line that counts is the `;`'s: a directive beside a `;` on a line of its own, below
the value, is trailing it too. A directive trailing a block's last declaration freezes nothing on either side.

## Reason

One placement, one meaning across languages: a directive freezes the construct below it when it is
alone on its line, and in TypeScript the statement it trails. A directive after a `;` or `}` has a
construct before it on its line, so freezing the one after it would point the opposite way to the
TypeScript rule.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
