# head_prettier_ignore_sequence_prettier_divergence

A sequence an own-line directive freezes in an `{#each}` head with an `as` binding keeps its pair:

```svelte
{#each
	// prettier-ignore
	(aaa  +  bbb, ccc)
as ddd}
```

The slice is the sequence's own span, inside the pair a sequence prints for itself, and the pair
is kept around it as around an unfrozen sequence. A bare one is not safe everywhere: where the
binding's `as` stands on the sequence's last line (inside a `<pre>`), a `lang="ts"` component
reads it into the last operand and the head does not parse, and tsv does not read a bare sequence
holding a type assertion ahead of the `as` on any line, which Svelte does.

Prettier keeps the pair and drops the directive with the freeze. Written inside the author's pair,
the directive moves onto the `{#each` line and is dropped on the next pass
(`audit_signature_inside_pair.txt`).

## Reason

Rule A binds a directive to the node that follows it; ◆comment_preservation ◆prettier_bug. See
[conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
