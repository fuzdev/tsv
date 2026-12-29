<script>
	// A block comment ending the comma's line stays there when the list breaks, and the next
	// declarator goes below
	let aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
	, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc;

	// Each comment keeps the author's side of the comma
	let aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa1 /* c1 */
	, /* c2 */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb1,
		cccccccccccccccccccccccccccccc1;

	// Contrast - a list that fits prints on one line
	let a, /* c */ b;
</script>
