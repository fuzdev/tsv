<script>
	// A block comment ending the comma's line stays there when the sequence breaks, and the
	// next operand goes below
	fn(
		(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc)
	);
	fn(
		(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa /* c1 */
		, /* c2 */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc)
	);

	// A sequence a line comment breaks
	fn(
		(a
		, /* c1 */
		b, // c2
		c)
	);

	// Contrast - a sequence that fits prints on one line
	fn((a, /* c */ b));
</script>
