# callback_generic_function_nested_type_trailing_comment_long_prettier_divergence

A `function` expression with type parameters, passed as the last of a plain call's several
arguments, whose sole parameter's object type holds a nested object type and is written expanded,
with a block comment trailing the line of the member that holds the nested type. The hug must hold
that member's line ([callback_generic_function_nested_type_long](../callback_generic_function_nested_type_long_prettier_divergence/)),
and the comment is part of the line: at 100 the hug holds it and tsv keeps the hug, the `<T>` flat;
at 101 the hug would break the nested type, so the arguments break out. A comment in the signature
changes nothing else
([callback_sole_param_block_body_hug_comment_long](../callback_sole_param_block_body_hug_comment_long_prettier_divergence/)).

Prettier keeps the hug at 100 with the object type flat and breaks the type parameter list
instead, the comment moving onto the next member's line (**Generic `function` callback hug**); at
101 both formatters break the arguments out. There is no flat authoring: written flat, the comment
leads the next member and sits on its line. `unformatted_ours_hugged` writes the 101 cell in the
hug's form; tsv normalizes it to `input`. `divergent_variant_hugged` is prettier's form of it, the
comment moved onto the next member's line: tsv keeps it there, leading that member, so it no longer
counts toward the nested member's line and both cells hug.

- **tsv**: `fn(lead, function <T>(a: {⏎\tb: { c: C…; e: E }; /* c */⏎\td: D;⏎}) {`
- **Prettier**: `fn(lead, function <⏎\tT⏎>(a: { b: { c: C…; e: E }; /* c */ d: D }) {`

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md)
§Hugged sole-parameter object type and §Generic `function` callback hug.
