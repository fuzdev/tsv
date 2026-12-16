<script lang="ts">
	// An own-line block comment before a numeric index keeps its own line, exactly
	// as at every other index kind — the bracket follows on the next line, and both
	// indent one level past the object, as behind a `//`.
	const a = arr
		/* c1 */
		[0];

	// The same gap at the end of a call chain.
	const b = foo
		.bar()
		/* c2 */
		[0];

	// At statement level, in a return and as an argument, after any head.
	arr
		/* c3 */
		[0];
	fn()
		/* c4 */
		[0];
	foo
		.bar()
		/* c5 */
		[0];
	function f() {
		return (
			fn()
				/* c6 */
				[0]
		);
	}
	outer(
		arr
			/* c7 */
			[0]
	);
	const c = fn()
		/* c8 */
		[0]!;
</script>
