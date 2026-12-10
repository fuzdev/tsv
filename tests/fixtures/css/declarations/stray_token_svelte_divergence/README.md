# Stray token in a rule block — Svelte Divergence

A style rule's block holds declarations, nested rules and at-rules. A token that
starts none of them — `/`, `)`, `%`, `!`, a number, a string — is a stray. Svelte's
`parseCss` reads a declaration with a scan that takes everything up to the `:` as
the property, so `/ color: red;` parses as a declaration whose property is `/`
and whose value is `color: red`. A browser drops that item whole: `/` is no
property name (css-syntax-3 §consume a block's contents).

**tsv** rejects at the stray token with `Unexpected token in rule block`, as an
at-rule's block rejects one (`Unexpected token in @media block`). Read past, the
token would leave `color: red` to parse as a live declaration — an inert line
made live — and a formatter printing that tree would change what the stylesheet
does. prettier (postcss) rejects the input too (`Unknown word`), so tsv's
rejection tracks the formatter oracle. The glued spellings (`%top: 1px`,
`!top: 1px`) are the same stray in front of a property name, and reject the same
way. A stray `;` is the exception: it is an empty declaration, which a block's
contents discard, so it still parses.

Because the canonical parser accepts the input, the rejection cannot be an
`input_invalid_*` fixture (which requires both parsers to reject). The
`tsv_rejects.txt` marker pins tsv's rejection while `expected_svelte.json`
records what Svelte keeps.

The message and its position for every stray-token kind, at every place in a
block one can stand, are pinned by `tests/css_stray_block_token.rs`.

See [conformance_svelte.md](../../../../../docs/conformance_svelte.md) §CSS
Parser Scope & Error Model ("Current behavior is hard-fail").
