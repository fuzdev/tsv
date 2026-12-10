# callback_generic_function_long_prettier_divergence

A `function` expression with type parameters, passed as the last of a plain call's several arguments,
whose signature does not fit flat on the call's line. tsv lays it out as it lays out the same
callback without type parameters: the arguments break out, and the signature breaks inside the
broken-out argument only where it needs to.

Prettier keeps the hug and breaks the type parameter list instead, a lone `T` included:
`printFunction` prints `typeParameters` outside the group the last-argument expansion flattens,
so the hug still fits by breaking `<…>`. The parameters stay flat on the `>(` line even where that
line runs past the print width (two parameters, a parameter too wide for the broken-out line, and
an object type holding a nested object type, which prettier collapses).

- **tsv**: `fn(⏎\tlead,⏎\tfunction <T>(a: A) {⏎\t\tg(a);⏎\t}⏎);`
- **Prettier**: `fn(lead, function <⏎\tT⏎>(a: A) {⏎\tg(a);⏎});`

The cells: the exact boundary on the call's line (at 100 the signature fits flat and both
formatters hug it flat; at 101 the divergence), two parameters, a return type, `async`, two type
parameters, a parameter too wide for the broken-out line, and a member chain. A sole parameter's
object type takes the hug rules of the non-generic callback, with the boundary on the broken-out
line: at 100 that line holds the flat object type and the arguments break out; at 101 the
callback keeps the hug with the object type broken. A short object type the author expanded keeps
the hug as written too, where prettier collapses it (**Hugged sole-parameter object type**), and so
does an authored expansion of an object type holding a nested object type, where the same callback
without type parameters breaks the arguments out.
Controls: without type parameters both formatters break the arguments out, and as the first
argument both hug and break the parameters.

`unformatted_ours_type_parameters_broken` is prettier's form, which tsv normalizes to `input`, but
for the short object type's authored-expansion cell, which keeps `input`'s form: tsv keeps
prettier's collapsed short object type flat. Collapsed, the object type holding a nested object
type does not fit on the broken-out line, so tsv hugs it broken, as `input` writes it.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md)
§Generic `function` callback hug.
