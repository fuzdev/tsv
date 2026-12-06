# Divergence: an own-line block comment in a pattern's bracket→`:` gap collapses

A block comment the author put on its own line between a destructuring pattern's closing
`}`/`]` and its `:` annotation. tsv collapses the unforced breaks and keeps the comment
**in its authored gap**, inline; prettier also keeps it in the gap: a single comment
reaches tsv's form over two passes (expanding the pattern first), and a run keeps each
comment on its own line with `:` flush below (`const [b] /* c1 */⏎/* c2 */⏎: U = y;`).

```ts
// authored         // tsv (one pass)             // prettier pass 1   // prettier pass 2
const { a }         const { a } /* c */ : T = x;  const {              const { a } /* c */ : T = x;
/* c */                                             a
: T = x;                                          } /* c */
                                                  : T = x;
```

Own-line-ness is authoring signal for a *leading* position, not a trailing one: a
single-line block trailing a head token is pure layout there, so tsv collapses its break
while preserving the side of the separator the author chose — which is the association
both keep. A run keeps its order with each comment distinct.

The inline authoring of this same gap is a **match** —
[pattern_bracket_colon_comment](../pattern_bracket_colon_comment/) — so prettier is a
fixed point on `input.svelte` and there is no `output_prettier.*`; the divergence is
entirely in what each formatter does with the own-line *authoring*. The in-bracket
authoring is dual-stable (`variant_own_line.svelte`): a comment written **inside** the
brackets is an authored position of its own, and tsv preserves it there rather than pulling it back
out — the two forms record two different associations, which is the point.
`audit_signature_own_line.txt` pins prettier's chain from the own-line authoring.

The pattern spelling of
[binding_key_colon_own_line_block_comment](../../../declarations/variable/binding_key_colon_own_line_block_comment_prettier_divergence/),
and the sibling of
[rename_key_colon_own_line_block_comment](../rename_key_colon_own_line_block_comment_prettier_divergence/).

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md)
§Comment Position Philosophy and
[conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md)
§Comment relocation.
