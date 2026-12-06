# jsdoc_type_cast_binding_default_own_line_prettier_divergence

A JSDoc cast in a **binding default** whose comment the author gave a line of its own — a
newline on both sides of it. That shape is the one the cast does not reflow: `//`-like, it
prints a **hardline** between the comment and its `(`, so the value hangs and the `=` ends
its line.

**tsv** hangs it, the same layout an own-line cast gets at every other value position (the
declarator's is pinned as the sibling's `variant_hung`). The comment and its `(` sit indented
under the `=`, and the cast survives intact.

**Prettier keeps the comment after the `=` but does not hang**: the `(` lands on the next
line at the binding's own indent (`objDefault = /** @type {A} */⏎(…)`). That is the
hardline-with-no-hang form described below, and it is not idempotent: prettier's second pass
joins the array-pattern default onto one line (`arrDefault = /** @type {A} */ (…)`).
`audit_signature.txt` pins that chain.

That is why this authoring is a fixture rather than a variant marker: every variant marker
asserts something about a **prettier-stable** form, and prettier's first pass is not one.
`input.svelte` is tsv's own fixed point, `output_prettier.svelte` is prettier's first pass,
and the signature carries the rest.

## The layout is structural, not a preference

The hang is what keeps the authoring convergent at all, which is what makes it different
from the *width*-decided break next door
([`jsdoc_type_cast_binding_default_break`](../jsdoc_type_cast_binding_default_break_prettier_divergence/),
the mid-line authoring tsv reflows). `jsdoc_cast_comment_is_own_line` drives **both** halves —
the cast's hardline and the enclosing layout's hang — and they have to agree: a hardline with
no hang leaves the `(` at the binding's own indent, a form the next pass collapses back to
the reflowed one. The three binding defaults reach their layout through
`build_assignment_pattern_doc` rather than the shared assignment layout, so each has to
apply the rule itself (`Printer::is_own_line_jsdoc_cast`).

⚠️ That predicate is deliberately **narrower** than `owned_leading_comment_hangs`, which
also hangs an *indentable* owned block (`= /*⏎ * c⏎ */ 1`). Prettier hangs such a block at a
**declarator** and keeps it inline at a binding default; tsv matches both, so widening the
test here would break a match that already holds
([member_init_multiline_block_comment](../../../declarations/enum/member_init_multiline_block_comment/)
pins the enum spelling of it). Only the cast's own hardline makes the hang structural.

The same rule at the fourth site this gap reaches — an enum member's `=`, TypeScript-only —
rides in [`jsdoc_type_cast_enum_member_break`](../jsdoc_type_cast_enum_member_break_prettier_divergence/)
as its `C` member.

## Reason

**Layout.** Both formatters keep the comment and the cast; prettier leaves the `(` flush below
the binding, a form that is not its own fixed point, where tsv hangs it.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
and [§JSDoc / paren semantics](../../../../../../docs/conformance_prettier_ts_comments.md#jsdoc--paren-semantics).
