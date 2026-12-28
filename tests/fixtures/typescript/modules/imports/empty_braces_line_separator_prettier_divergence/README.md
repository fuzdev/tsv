# empty_braces_line_separator_prettier_divergence

Empty import braces whose only line break is U+2028 LINE SEPARATOR
(`unformatted_ours_line_separator.svelte`) or U+2029 PARAGRAPH SEPARATOR
(`unformatted_ours_paragraph_separator.svelte`), alone and beside a comment. Both are whitespace
between two tokens, as a newline is, so the braces are empty and the import keeps its `{} from`.

`input.svelte` holds the same program with `\n` line ends.

**tsv** prints the comment from inside the braces behind `from`, a `//` with the source indented
below it:

```
import {} from // c1
	'c';
```

**Prettier** agrees on everything but that indent, leaving the source flush (`'c';`).

## Reason

The indent is the one [source_line_comment](../source_line_comment_prettier_divergence/) covers.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) ("Import keyword/`from`→source (line)").
