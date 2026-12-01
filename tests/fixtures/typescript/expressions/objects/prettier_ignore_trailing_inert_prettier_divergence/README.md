# prettier_ignore_trailing_inert_prettier_divergence

A directive **trailing a member's line** is **inert** at object-literal member
positions: a directive freezes what follows only when it is alone on its line, so nothing
freezes in either direction and the members format normally.

Prettier honors the placement backward — the trailing directive freezes the
**preceding** member. `prettier_variant_frozen.svelte` holds that
prettier-stable form (`a:   1` kept frozen); tsv normalizes it to
`input.svelte`.

## Reason

A directive freezes the construct that follows it only when it is alone
on its line. An inert trailing
directive can never silently misbind to an adjacent member.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
