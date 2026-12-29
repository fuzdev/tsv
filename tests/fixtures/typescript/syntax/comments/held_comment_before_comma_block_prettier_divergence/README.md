# held_comment_before_comma_block_prettier_divergence

An item that ends on a comment inside a pair the output drops (`[x + (a⏎/* c1 */⏎), /* c2 */⏎b]`)
holds that comment back to the line's end, behind its comma. A block comment after the comma, with
its line ending there, would usually stay on the comma's line, but here it would print ahead of the
held one. In an array, an object literal, a destructuring pattern and an enum it leads the next item
instead, and the two keep their source order. Prettier moves it before the comma, ahead of the held
comment (`variant_stripped_pair`), in two passes (`prettier_intermediate_to_variant_stripped_pair`)
— but not behind a type argument that ends on a line comment (`B<(C // c1⏎), /* c2 */⏎D>`), where it
keeps the source order as tsv does.

A multi-line comment from a pair in a type (`x as (W /* c1⏎c1 */⏎), /* c2 */⏎X`) is held the same
way, and tsv prints it behind the comma; prettier keeps it ahead of the comma.

Not every list does this. The type arguments here keep the order, but not where a `//` on a later
argument or below the block breaks the list. A call's arguments, a parameter list and a
declaration's declarators can print the block on the comma's line ahead of the held comment
(`f(x + (a // c1⏎), /* c2 */⏎b)` → `x + a, /* c2 */ // c1⏎b`), and a sequence can print it ahead of
the comma, as prettier does (`(x + a /* c2 */, // c1⏎b)`).

An array, an object literal, a destructuring pattern and an enum decide before the layout is known,
so there the block leads the next item wherever the item could still hold the comment. That takes in
a call that breaks around the comment and prints it inside (`[fn(x + (y // c1⏎)), /* c2 */⏎s]`).

A comment is not held where the output drops no pair (`[f(a // c1⏎), /* c2 */⏎b]`), where a kept pair
prints it inside
([kept_pair_comment_before_comma_block](../kept_pair_comment_before_comma_block_prettier_divergence/)),
or where a multi-line block follows it ahead of the comma
(`[fn(x + (y // c1⏎)) /* c2⏎c2 */, /* c3 */⏎s]`). The block after the comma stays on its line there.

Behind a member of a sequence prettier moves the held comment too
([held_comment_before_comma_block_member](../held_comment_before_comma_block_member_prettier_divergence/)).

The usual rule is
[element_after_comma_block_stranded](../../../expressions/arrays/element_after_comma_block_stranded_prettier_divergence/).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
