<script lang="ts">
	// A trailing block after a non-last argument still breaks a composition call open
	new Decl(
		mods.find((m) => m) /* c1 */,
		'd'
	);
	new Decl(
		mods.find((m) => m)! /* c2 */,
		'd'
	);
	new Decl(
		a,
		mods.find((m) => m) /* c3 */,
		'd'
	);
	new Decl(
		(x) => x /* c4 */,
		(y) => y
	);
	const v = new Decl(
		mods.find((m) => m) /* c5 */,
		'd'
	);
	// the plain call lays out the same way
	declOf(
		mods.find((m) => m) /* c6 */,
		'd'
	);
	// a trailing block after the last argument, and a leading one on the next
	new Decl(
		mods.find((m) => m),
		'd' /* c7 */
	);
	new Decl(
		mods.find((m) => m),
		/* c8 */ 'd'
	);
</script>
