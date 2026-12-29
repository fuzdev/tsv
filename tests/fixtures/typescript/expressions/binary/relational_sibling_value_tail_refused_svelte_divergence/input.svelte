<script lang="ts">
	// Two comparisons in comma siblings, to tsc and to acorn-typescript alike, which
	// `expected_svelte.json` records and tsv rejects: between the `<` and the `>` the
	// printed form of each line would spell a type-argument list, so the line would read
	// back as a generic call.

	// a paren shell the printer strips, leaving a name that takes a list, or in an arrow
	// function's block body a member
	fn(a < b, (c) < d >> (e, f));
	fn(a < b, () => { x: (c).d; }, e > (f, g));

	// a paren shell behind a `<<` that leads a name alone, which tsc reads as a type
	// parameter: the printed line is one tsc can reject
	fn(a << b, (b()) < c, (e).f > (f, g));

	// a line break ahead of a `[`, which the printer folds into an indexed access
	fn(a < b, c
		[d] > (e, f));
</script>
