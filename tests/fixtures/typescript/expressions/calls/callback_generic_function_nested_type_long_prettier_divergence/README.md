# callback_generic_function_nested_type_long_prettier_divergence

A `function` expression with type parameters, passed as the last of a plain call's several
arguments, whose sole parameter's object type holds a nested object type and does not fit flat on
the call's line.

Prettier keeps the hug with the object type flat and breaks the type parameter list instead
(**Generic `function` callback hug**). tsv lays the object type out by the hug rules of the
callback without type parameters, with the boundary on the broken-out line: where that line holds
the flat object type the arguments break out; where it does not, the callback keeps the hug with
the `<T>` flat and the object type broken, its nested type flat, however the object type was
written. That hug must hold the line of each member holding a nested type: where that line
overflows the hug, the hug would break the nested type, and tsv breaks every argument out with the
nested type broken inside the broken-out argument.

- **tsv**: `fn(lead, function <T>(a: {⏎\tb: { c: C; e: E };⏎\td: D;⏎}) {⏎\tg(a);⏎});`
- **Prettier**: `fn(lead, function <⏎\tT⏎>(a: { b: { c: C; e: E }; d: D }) {⏎\tg(a);⏎});`

The cells: the exact boundary on the broken-out line (at 100 it holds the flat object type and the
arguments break out; at 101 the hug), a member chain, which stays flat around the hug, and the
exact boundary on the nested member's line in the hug (at 100 the hug; at 101 every argument
breaks out). Controls: under `new` both formatters keep the hug and break the object type, and
its nested type too where the hug cannot hold the nested member's line; without type parameters
both break every argument out.

`prettier_variant_type_parameters_broken` is prettier's form of each callback written with its
nested type flat: prettier keeps a nested type the author expanded, so for the 101 nested member's
cell it differs from `output_prettier`. `unformatted_ours_parenthesized` writes each callback flat
inside parentheses, and `unformatted_ours_member_line_hugged` writes the 101 nested member's cell as
the hug with its nested type flat; prettier formats both to `prettier_variant_type_parameters_broken`,
and tsv normalizes all three to `input`.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md)
§Generic `function` callback hug.
