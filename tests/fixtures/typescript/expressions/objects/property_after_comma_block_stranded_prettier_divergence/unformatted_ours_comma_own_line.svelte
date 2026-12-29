<script>
	// A block comment ending the comma's line stays there when the object breaks, and the next
	// property goes below
	const a = {
		property1: 1
		, /* c */
		property2: 2
	};

	// A run of blocks stays whole, each comment on the author's side of the comma
	const b = {
		property1: 1
		, /* c1 */ /* c2 */
		property2: 2
	};
	const c = {
		property1: 1 /* c1 */
		, /* c2 */
		property2: 2
	};

	// Only the comment that ends the comma's line - the one below it leads the next property
	const d = {
		property1: 1
		, /* c1 */
		/* c2 */
		property2: 2
	};
	const e = {
		property1: 1
		, /* c1 */
		// c2
		property2: 2
	};
</script>
