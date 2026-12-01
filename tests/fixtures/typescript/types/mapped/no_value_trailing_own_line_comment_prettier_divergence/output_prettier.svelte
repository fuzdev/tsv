<script lang="ts">
	// a comment on its own line after a mapped member without a value type keeps that line
	type A = {
		[
			K in T
			// c1
		];
	};
	type B = {
		[
			K in T
			/* c2 */
		]?;
	};

	// and the author's blank line above it
	type C = {
		[
			K in T

			// c3
		];
	};
	type D = {
		readonly [
			K in T // c4

			/* c5 */
			// c6
		];
	};

	// a block on the member's line trails it
	type E = {
		[
			K in T /* c7 */
			// c8
		];
	};

	// a comment ahead of the optional modifier keeps its side of it
	type G = {
		[
			K in T /* c10 */
			// c11
		]?;
	};
	type H = {
		[
			K in T // c12
			/* c13 */
		]-?;
	};

	// control: with a value type
	type F = {
		[K in T]: V;

		// c9
	};
</script>
