<script>
	// A block comment ending the comma's line stays there when the pattern breaks, and the
	// next element goes below
	const [
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc
	] = arr1;
	const {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa1
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb1,
		cccccccccccccccccccccccccccccc1
	} = obj1;

	// Assignment targets take it too
	[
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc
	] = arr2;
	({
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa1
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb1,
		cccccccccccccccccccccccccccccc1
	} = obj2);

	// A pattern a line comment expands
	const [
		a2
		, /* c1 */
		b2, // c2
		c2
	] = arr3;
	const {
		a3 /* c1 */
		, /* c2 */
		b3, // c3
		c3
	} = obj3;
</script>
