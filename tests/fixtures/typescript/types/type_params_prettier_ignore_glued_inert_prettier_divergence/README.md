# type_params_prettier_ignore_glued_inert_prettier_divergence

A **glued** ignore directive before a type parameter is **inert**: a directive freezes
what follows only when it is alone on its line, so the parameter formats normally —
a multi-line parameter expands the declaration's `<…>` by ordinary layout, on a
function and a class method alike.

Prettier honors the glued placement, freezing the parameter and gluing the
angle brackets flat around the frozen slice. `prettier_variant_frozen.svelte`
holds that prettier-stable form; tsv normalizes it to `input.svelte`.

## Reason

A directive freezes the construct that follows it only when it is alone
on its line.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
