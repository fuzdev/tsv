# element_after_comma_block_stranded_prettier_divergence

A block comment after an element's comma, with its line ending there (`[a, /* c */⏎b]`), stays on the
comma's line when the array breaks, and the next element goes below it. Prettier moves the comment
before the comma. The other comma lists do the same with a block behind an item that holds no comment
back; behind one that does, they differ (the last point below).

- A run of blocks stays whole, and each comment keeps the author's side of the comma (`b`, `c`).
- The run ends at the first comment with a newline after it; what is below leads the next element
  (`d`).
- An author's blank line below the comment is kept (`g`, `h`).
- An array of numbers fills its lines, and the comment ends the line it is on: the numbers below
  start a new one (`i`). Prettier fills on past the comment.
- An element that ends on a comment inside a pair the output keeps changes nothing (`m`, `n`). In a
  pair the output drops, the comment waits for the line's end and the block leads the next element —
  [held_comment_before_comma_block](../../../syntax/comments/held_comment_before_comma_block_prettier_divergence/).

An array that fits prints on one line, with the comment between the two elements —
[end_of_line_block_comment](../end_of_line_block_comment_prettier_divergence/).
Ahead of a hole the comment slides to the next real element (`l`, `unformatted_ours_before_hole`);
Prettier keeps it with the element before the hole (`variant_before_hole`).

The comma on a line of its own with the comment (`unformatted_ours_comma_own_line`) is the same
authoring: tsv puts the comma back behind its item, and the comment stays behind the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
