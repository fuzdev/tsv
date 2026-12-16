<script lang="ts">
	// An own-line block comment between the object and the `[` of a computed access
	// keeps its own line, and the bracket follows on the next line, both one level past
	// the object, as behind a `//`.
	const a = arr
		/* c1 */
		[i];

	// A trailing block stays on the object's line; the own-line one keeps its line.
	const b = arr /* c2 */
		/* c3 */
		[i];

	// A run glued on one line stays before the `[` in both formatters.
	const c = arr /* c4 */ /* c5 */[i];

	// A comment glued after a multiline block also stays before the `[` in both.
	const d =
		arr /* m1
	m2 */ /* c6 */[i];

	// An ASSIGNMENT EXPRESSION answers exactly as the declarator does.
	zz = arr /* c8 */
		/* c9 */
		[i];

	// The optional form's `?.[` answers the same way.
	const e = arr
		/* c7 */
		?.[i];

	// At statement level, in a return and as an argument, after any head.
	arr
		/* c10 */
		[i];
	fn()
		/* c11 */
		[i];
	foo
		.bar()
		/* c12 */
		[i];
	function f() {
		return (
			arr
				/* c13 */
				[i]
		);
	}
	outer(
		fn()
			/* c14 */
			[i]
	);
</script>
