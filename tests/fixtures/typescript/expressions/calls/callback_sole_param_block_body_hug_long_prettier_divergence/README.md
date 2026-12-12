# callback_sole_param_block_body_hug_long_prettier_divergence

A call argument that is a block-bodied arrow (or `function`) whose sole parameter carries an
object type authored flat but too wide to fit flat on the broken-out argument line. tsv counts
that width break as authored, so the object type expands inside the hug the block body keeps —
the form [callback_sole_param_block_body_hug](../callback_sole_param_block_body_hug_prettier_divergence/)
pins for an authored expansion — as the last argument of a plain call, a `new` expression and a
member chain of one or two calls, after a preceding argument, as the first argument
(`reduce(…, '')`), with a return type, for a sole destructured parameter, holding an empty
nested object type (it has nothing to break), and in a template expression. More cells pin the
authored side of an object type holding a nested object type: written expanded, it keeps the hug
from where the flat hug no longer fits on the call's line (101) to where the broken-out argument
line still holds it flat (100; a `function` callback with an object return type ends that line
at the return type's `{`, a first argument at its comma; a lone arrow's window is one column
wide), while prettier breaks the arguments out with it flat; past that line both formatters
break the arguments out with it expanded
([callback_sole_param_nested_type_long](../callback_sole_param_nested_type_long/)). In a member
chain the kept hug sits in the expanded chain, where a literal without a nested type keeps the
chain flat. Where the broken-out argument would break the nested type itself for width (its
member line at 101 there — inside the expanded chain, in a member chain), tsv keeps the authored
hug as long as the hug holds that line a level shallower (the lone argument of a member chain
that expands on its own aside); prettier breaks the arguments out with the nested type broken,
its member chain flat only from its second pass (so prettier's output of that cell is not its own
fixed point, and `audit_signature.txt` pins prettier's chain). As the first argument of a member
chain an earlier call's function argument expands, tsv keeps the hug in the expanded chain, and
prettier's broken-out form is its fixed point in one pass. A comment in the signature changes
nothing: an expanded literal holding one takes the flat hug where its comment-free twin does
([callback_sole_param_block_body_hug_comment_long](../callback_sole_param_block_body_hug_comment_long_prettier_divergence/)).

The window is exact and the fixture pins its boundary on that line wherever it ends or sits — after
a preceding argument, at an empty body's `}`, at the first argument's comma, at a `function`
callback's object return type's `{` (the group around its lone parameter measures the line only
that far), and a level deeper in an expanded member chain: at 100 the broken-out argument line
holds the flat object type, so both formatters break the arguments out and keep it flat (the
`function`'s return type breaks instead); at 101 tsv hugs. Controls outside it: an expression body
breaks every argument out in both formatters, a lone `function` callback hugs in both, so does one
under `new` (whose hug keeps the parameters breakable, so the object type breaks inside it), and an
object type holding a nested object or mapped type — in a member, or annotating a nested function
type's parameter — breaks every argument out in both: the nested type breaks for width there, and
that break, read back as authored, refuses the hug.

Prettier prints the hug's parameters only when the flat signature fits on the callee line, so
here it breaks every argument out and the object type, inside the broken-out argument, breaks for
width. Read back by tsv, that break is an authored expansion and takes the hug — so prettier's
form is not a tsv fixed point, and printing it from the flat authoring would give one document
two tsv forms. tsv prints the hug in one pass instead. `unformatted_ours_flat_literal` writes
flat each object type whose width break the fixture pins (the cells pinning an authored expansion
keep it, among them the comment cell, whose expansion normalizes to the flat hug; its expanded
object types gain a `;` per member, so it is not a whitespace-only variant); prettier's output of
it is `output_prettier`.

- **tsv**: `fn(lead, (a: {⏎\tb: C;⏎\td: E…;⏎}) => {⏎\tg(a);⏎});`
- **Prettier**: `fn(⏎\tlead,⏎\t(a: {⏎\t\tb: C;⏎\t\td: E…;⏎\t}) => {⏎\t\tg(a);⏎\t}⏎);`

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md)
§Hugged sole-parameter object type.
