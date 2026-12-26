<script lang="ts">
	// An own-line `//` ahead of a call in a chain value: the head stays on the `=` line while it
	// fits, and the `=` breaks when it does not

	// Assignment, head line at 100
	v1aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = x
		// c
		.a();

	// Assignment, head line at 101
	v2aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		x
			// c
			.a();

	// Wrapped, head line at 100
	v3aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = await x
		// c
		.a();

	// Wrapped, head line at 101
	v4aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		await x
			// c
			.a();

	// Declarator, head line at 100
	const v5aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = x
		// c
		.a();

	// Declarator, head line at 101
	const v6aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		x
			// c
			.a();

	// Declarator, wrapped, head line at 100
	const v7aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = await x
		// c
		.a();

	// Declarator, wrapped, head line at 101
	const v8aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		await x
			// c
			.a();

	// Object pattern, which stays whole, head line at 100
	const { v9aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b9 } = await x
		// c
		.a();

	// Object pattern, which stays whole, head line at 101
	const { v10aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b10 } =
		await x
			// c
			.a();

	// Type annotation, which stays whole, head line at 100
	const v11aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Aaaa<B, C> = !x
		// c
		.a();

	// Type annotation, which stays whole, head line at 101
	const v12aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Aaaa<B, C> =
		!x
			// c
			.a();
</script>
