<script lang="ts">
	// An own-line block comment between the object and the `[` of a computed access
	// keeps its own line, and the bracket follows on the next line, both one level past
	// the object, as behind a `//`.
	const a =
		/* c1 */
		arr[i];

	// A trailing block stays on the object's line; the own-line one keeps its line.
	const b =
		/* c3 */
		arr /* c2 */[i];

	// A run glued on one line stays before the `[` in both formatters.
	const c = arr /* c4 */ /* c5 */[i];

	// A comment glued after a multiline block also stays before the `[` in both.
	const d =
		arr /* m1
	m2 */ /* c6 */[i];

	// An ASSIGNMENT EXPRESSION answers exactly as the declarator does.
	zz =
		/* c9 */
		arr /* c8 */[i];

	// The optional form's `?.[` answers the same way.
	const e =
		/* c7 */
		arr?.[i];

	// At statement level, in a return and as an argument, after any head.
	/* c10 */
	arr[i];
	/* c11 */
	fn()[i];
	/* c12 */
	foo.bar()[i];
	function f() {
		return (
			/* c13 */
			arr[i]
		);
	}
	outer(
		/* c14 */
		fn()[i]
	);
</script>
