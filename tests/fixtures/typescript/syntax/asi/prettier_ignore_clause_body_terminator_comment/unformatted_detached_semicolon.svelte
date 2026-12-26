<script lang="ts">
	// a directive in the consequent, a comment ahead of the `;` of the `else` body
	if (a) {
		// prettier-ignore
		b( 1 );
	} else c() // c1
	;

	if (a)
		// prettier-ignore
		b( 1 );
	else c() /* c2 */;

	// above the `else`
	if (a) b();
	// prettier-ignore
	else c() /* c3 */;

	// in the header's parens
	while (
		// prettier-ignore
		a
	)
		b() /* c4 */;

	for (const x of [
		// prettier-ignore
		1
	])
		b() // c5
	;

	if (a) c();
	else if (
		// prettier-ignore
		a
	)
		c() /* c6 */;

	// CONTROL: no directive
	if (a) b();
	else c() // c7
	;
</script>
