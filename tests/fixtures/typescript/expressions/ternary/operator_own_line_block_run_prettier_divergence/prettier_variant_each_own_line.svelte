<script>
	// Two block comments each on a line of its own join their branch when the conditional
	// fits on one line
	const a = b
		? /* c1 */
			/* c2 */
			c
		: d;
	const e = f
		? g
		: /* c1 */
			/* c2 */
			h;

	// Contrast - a conditional that breaks keeps their lines
	const i =
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			? /* c1 */
				/* c2 */
				j
			: k;
</script>
