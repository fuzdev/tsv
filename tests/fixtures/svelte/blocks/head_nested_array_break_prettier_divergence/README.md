# head_nested_array_break_prettier_divergence

An array of arrays or objects in a block head: `{#each [[0, 0], [6, 0]] as [a, b]}`.

**tsv**: breaks the array one element per line at any width, as it does in `<script>` and in
an `{expr}` tag. The rule is the array's: two or more elements, all arrays or all objects,
each with two or more entries. It reads the same as the head itself, as an argument in it, and
as an `{#each}` key. The array ends on its own `]` at the tag's indent, so the clause and the
`}` continue that line.

**Prettier**: has the same rule for the array and applies it in `<script>` and `{expr}`, but
its Svelte plugin removes the soft line breaks from a block head, and the array's break with
them, so the head stays on one line.

## Reason

The array keeps one shape wherever it is written. tsv lays out a block head as it does any
other expression position, and only the line length differs between the two outputs.

The controls: an array with one element, or whose elements hold one entry each, stays on the
line in both formatters, and the same array in an `{expr}` tag breaks in both.

See [conformance_prettier_svelte.md](../../../../../docs/conformance_prettier_svelte.md#svelte-blocks) §Svelte: Blocks (An array of arrays or objects).
