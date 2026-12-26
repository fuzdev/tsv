<script lang="ts">
	// A `//` between a callee and its argument list takes no width: the `=` breaks only when the
	// callee is over width

	// Empty arguments, comment past the print width
	const v1 = x
		.a // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		();

	// Empty arguments, callee at 100
	const v2aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = x
		.a // c
		();

	// Empty arguments, callee at 101
	const v3aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = x
		.a // c
		();

	// With an argument, comment past the print width
	const v4 = x
		.a // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		(y);

	// With an argument, callee at 100
	const v5aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = x
		.a // c
		(y);

	// With an argument, callee at 101
	const v6aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = x
		.a // c
		(y);

	// Optional call, comment past the print width
	const v7 = x
		.a // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		?.(y);

	// Optional call, callee at 100
	const v8aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = x
		.a // c
		?.(y);

	// Optional call, callee at 101
	const v9aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = x
		.a // c
		?.(y);

	// Plain callee
	const v10 =
		x // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		(y);

	// Plain callee, optional call
	const v11 =
		x // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		?.();

	// Assignment
	v12 = x
		.a // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		(y);

	// Awaited
	const v13 = await x
		.a // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		(y);

	// `new`
	const v14 =
		new Foo // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		(y);

	// `new`, callee at 101
	const v15aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		new Foo // c
		(y);

	// `import()`
	const v16 = import(
		// ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		'y'
	);

	// A second `//`
	const v17 = x
		.a // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		(
			// d
			y
		);

	// Multi-line block ahead of the `//`, which then has a line of its own
	const v18 = x
		.a /* b
	b */
		(
			// ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			y
		);

	// A directive, which keeps a line of its own
	const v19 = x
		.a
		// prettier-ignore
		();
</script>
