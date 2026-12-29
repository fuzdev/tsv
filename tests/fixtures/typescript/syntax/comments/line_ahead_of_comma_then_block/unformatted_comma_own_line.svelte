<script lang="ts">
	// A line comment ahead of the comma goes behind it, and a block comment ending the comma's
	// line leads the next item
	let a = 1 // c1
		, /* c2 */
		b = 2;

	class A
		implements
			B // c1
			, /* c2 */
			C {}

	interface D
		extends
			E // c1
			, /* c2 */
			F {}

	for (
		let c = 1 // c1
			, /* c2 */
			d = 2;
		;
	) {}
</script>
