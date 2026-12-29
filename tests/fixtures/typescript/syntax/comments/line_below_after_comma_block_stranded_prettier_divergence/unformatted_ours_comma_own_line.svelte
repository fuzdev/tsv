<script lang="ts">
	// A block comment ending the comma's line stays there with a line comment below it, which
	// leads the next item
	let a = 1
	, /* c1 */
		// c2
		b = 2;

	class A
		implements
			B
			, /* c1 */
			// c2
			C {}

	for (
		let c = 1
		, /* c1 */
			// c2
			d = 2;
		;
	) {}

	fn(
		(e
		, /* c1 */
		// c2
		f)
	);

	// A comment ahead of the comma keeps its own side
	let g = 1 /* c1 */
		, /* c2 */
		// c3
		h = 2;
</script>
