<script lang="ts">
	// A `//` behind the block stays behind it, inside the operator's pair.
	void (
		(a, b) /* c1 */ // d1
	);

	!(
		(a, b) /* c2 */
		// d2
	);

	async () => {
		await (
			(a, b) /* c3 */ // d3
		);
	};

	// A comment behind the shell stays behind the run in it.
	void (
		(a, b) /* c4 */ // d4
		/* e4 */
	);
</script>
