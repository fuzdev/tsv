<script>
	// Expand-first-arg pattern (setTimeout) with trailing comment
	setTimeout(
		() => {
			tick();
		},
		100 // trailing comment
	);

	// Multiple function args with trailing comment
	fn(
		(a) => a,
		(b) => b // trailing comment
	);

	// A test call whose callback carries a comment is no test call: its arguments break out
	it(
		'test',
		() => {
			expect(true).toBe(true);
		} // trailing comment
	);

	// ... and an own-line comment stays below the trailing one
	it(
		'test2',
		() => {
			expect(true).toBe(true);
		} // trailing comment
		// own-line comment
	);

	// ... and a trailing block stays on its argument
	it(
		'test3',
		() => {
			expect(true).toBe(true);
		} /* b */
	);

	// Template literal with newlines and trailing comment
	fn(`line1
line2`); // trailing comment

	// Template literal: an own-line comment follows the relocated one
	fn(`line3
line4`); // trailing comment
	// own-line comment
</script>
