# callback_generic_function_sole_argument_long_prettier_divergence

`callback_generic_function_long_prettier_divergence` with the `function` as a plain call's sole
argument: a `function` expression with type parameters whose every parameter is an identifier
without a type annotation (or that has none), and whose signature does not fit flat on the call's
line. tsv lays it out as it lays out the same callback without type parameters: the argument breaks
out, and the signature breaks inside it only where it needs to.

Prettier keeps the hug and breaks the type parameter list instead, a lone `T` included:
`printFunction` takes the parameter-flattening path for a sole argument when every parameter is an
untyped identifier, as it does for the last of several arguments, and prints `typeParameters`
outside the group it flattens. The parameters stay flat on the `>(` line even where that line runs
past the print width.

- **tsv**: `fn(⏎\tfunction <T>(a, b) {⏎\t\tg(a);⏎\t}⏎);`
- **Prettier**: `fn(function <⏎\tT⏎>(a, b) {⏎\tg(a);⏎});`

The cells: the exact boundary on the call's line (at 100 the signature fits flat and both
formatters hug it flat; at 101 the divergence), a signature too wide for the broken-out line, and
a function with no parameters, whose type parameter list alone overflows. Controls: a parameter
with a type annotation, where prettier's hug keeps the parameters breakable and both formatters hug
and break them, and the callback without type parameters, where both break the argument out.

`unformatted_ours_type_parameters_broken` is prettier's form, which tsv normalizes to `input`.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md)
§Generic `function` callback hug.
