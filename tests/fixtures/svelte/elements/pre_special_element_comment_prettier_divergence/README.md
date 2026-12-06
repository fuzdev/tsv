# pre_special_element_comment_prettier_divergence

A `//` in the head of a special element inside `<pre>`. The head is the whitespace-sensitive
family's, so a `//` takes the same two shapes it takes on a `<pre>` or a component there:

- inside the `this={…}` binding, the comment carries a line break inside the braces, so the list
  wraps and the `>` hugs the `}`;
- ending the attribute list, the `>` cannot share the comment's line, so it takes the next line
  one level in, and the closing tag dangles its `>`.

Every break lands inside a tag, so the text inside `<pre>` is untouched.

- `input.svelte` — tsv's form.
- `unformatted_ours_compact.svelte` — each list on the tag-name line; tsv normalizes it to
  `input.svelte`.
- `output_prettier.svelte` — prettier moves the comment out of the `this` binding onto a line of
  its own after it (`this={tag}⏎\t\t// c⏎\t>`), and moves a list-ending `//` into the closing tag
  (`</svelte:element // c`), which Svelte's parser rejects — so prettier cannot reformat its own
  output and the file has no stable prettier form.

## Reason

Comment position and a prettier bug: the comment stays where the author put it, and prettier's
output for the list-ending case does not parse. See the `//` entry in
[conformance_prettier_svelte.md §Svelte: Attributes](../../../../../docs/conformance_prettier_svelte.md#svelte-attributes)
and "Trailing comments in `{...}`" in the same section.
