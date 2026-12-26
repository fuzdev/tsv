<script lang="ts">
	// An own-line `//` in a chain with no call keeps its line, and a wrapped chain hangs under the
	// `=`

	// Unwrapped
	v = x
		// c
		.a
		.b;

	// `await`
	v =
		await x
			// c
			.a
			.b;

	// `!`
	v =
		!x
			// c
			.a
			.b;

	// Declarator
	const v1 =
		await x
			// c
			.a
			.b;

	// Own-line block ahead of a computed member
	v =
		await x
			/* c */
			[k];

	// Past the last call of a chain that holds one
	v =
		await f()
			// c
			.a;
</script>
