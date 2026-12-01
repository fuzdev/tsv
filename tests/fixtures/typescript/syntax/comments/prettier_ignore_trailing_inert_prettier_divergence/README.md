# prettier_ignore_trailing_inert_prettier_divergence

A directive trailing a member of a list that is not a statement list — a class property, a method, an
enum member, a declarator — is **inert**: a trailing directive freezes a statement,
and a member is not one. A directive glued ahead of a statement that shares its line, and one alone on
its line with no statement after it, are inert too.

Prettier freezes the node the comment attaches to: the preceding member, the statement after a glued
directive, the last statement before one alone on its line. `prettier_variant_frozen.svelte` holds that
form and tsv normalizes it to `input.svelte`.

## Reason

A directive freezes the construct below it when it is alone on its line, or the statement it trails.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
