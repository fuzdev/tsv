# callback_sole_param_block_body_hug_comment_long_prettier_divergence

A block-bodied callback argument whose hugged sole parameter's object type, written flat, is too
wide for the broken-out argument line, with a single-line block comment in its signature. The
comment rides along wherever the signature prints it, so the callback takes the hug rules of the
comment-free signature
([callback_sole_param_block_body_hug_long](../callback_sole_param_block_body_hug_long_prettier_divergence/)):
tsv counts the object type's width break as authored and keeps the hug with the object type
expanded, the comment in its position; prettier breaks every argument out with the object type
broken inside the broken-out argument.

- **tsv**: `fn(lead, (a: {⏎\tb: C;⏎\t/* c */ d: D;⏎}) => {⏎\tg(a);⏎});`
- **Prettier**: `fn(⏎\tlead,⏎\t(a: {⏎\t\tb: C;⏎\t\t/* c */ d: D;⏎\t}) => {⏎\t\tg(a);⏎\t}⏎);`

The cells, each at the exact boundary on the broken-out line (at 100 it holds the flat object type
and both formatters break the arguments out, except at a generic `function`, where prettier breaks
the type parameters instead, **Generic `function` callback hug**; at 101 the hug): a comment
between members of an arrow's object type, after the `{` of a `function`'s, before the `}` of a
generic `function`'s, between the annotation's `:` and the object type in a member chain, a doc block in a lone argument, a
comment between an arrow's `)` and its `=>`, and one inside a generic `function`'s type parameters.
A generic `function` whose object type holds a nested object type keeps its hug only while the hug
holds the line of that member, the comment on the line included: at 100 the hug, at 101 the
arguments break out — for a comment leading that member, first or later in the object type; one
leading the member after it prints on that member's line and does not count (a cell where it would
take the nested member's line to 101 keeps the hug), and one trailing it counts too
([callback_generic_function_nested_type_trailing_comment_long](../callback_generic_function_nested_type_trailing_comment_long_prettier_divergence/)).
Under `new` both formatters hug at 101. Controls: a line comment, which breaks the object type in
every printing, and a comment ahead of the parameter, which declines the parameter's hug — both keep
the arguments broken out in both formatters.

`unformatted_ours_flat_literal` writes every object type flat; tsv normalizes it to `input`.
`prettier_variant_flat_literal` is prettier's form of it: prettier keeps a nested type the author
expanded, so for the generic `function`'s 101 nested member's cell it differs from
`output_prettier`; tsv normalizes it to `input` too.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md)
§Hugged sole-parameter object type and §Generic `function` callback hug.
