<script lang="ts">
	// Two comparisons in comma siblings, to tsc and to acorn-typescript alike, which
	// `expected_svelte.json` records and tsv rejects: between the `<` and the `>` the
	// printed form of each line would spell a type-argument list, so the line would read
	// back as a generic call.

	// a paren shell the printer strips, leaving a name that takes a list
	fn(a < b, (c) < d >> (e, f));

	// in an arrow function's block body, a shell that leaves a member, where the pair around
	// the comparison might not end the list: ahead of another `>` in the body, and in frozen text
	fn(a < b, () => { x: (c).d; g(h<i, j>(k)); }, e > (f, g));
	fn(
		// prettier-ignore
		k  &&  a < b, () => { x: (c).d; }, e > (f, g));

	// a `=>` behind a signature's `)` there, which tsc can read on past
	fn(a < b, () => { return () => { h.k(); }; }, e > (f, g));

	// a paren shell behind a `<<` that leads a name alone, which tsc reads as a type
	// parameter: the printed line is one tsc can reject
	fn(a << b, (b()) < c, (e).f > (f, g));

	// a line break ahead of a `[`, which the printer folds into an indexed access
	fn(a < b, c
		[d] > (e, f));
</script>
