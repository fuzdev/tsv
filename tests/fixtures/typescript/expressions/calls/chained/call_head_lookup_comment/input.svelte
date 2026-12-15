<script lang="ts">
	// comments around a lookup after a call head stay in place; the lookup opens the second group
	fn()
		[
			// c1
			b.p
		].c()
		.d();
	const a = fn()
		[
			// c2
			key.p
		].filter((x) => x)
		.map((x) => x);
	fn() /* c3 */
		.p.filter((x) => x)
		.map((x) => x);
	fn()
		[key] // c4
		.filter((x) => x)
		.map((x) => x);
	fn()
		.p // c5
		.filter((x) => x)
		.map((x) => x);
	fn()
		// c6
		.p.filter((x) => x)
		.map((x) => x);
	fn()
		[/* c7 */ key].filter((x) => x)
		.map((x) => x);
	fn()
		[key /* c8 */].filter((x) => x)
		.map((x) => x);
</script>
