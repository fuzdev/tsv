<script lang="ts">
	// A module path call with a comment beside its path lays out as any call: the `=` breaks only
	// when the line up to `(` is over width

	// `import()`, line comment, `(` line at 100
	const v1aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = import(
		'x' // c
	);

	// `import()`, line comment, `(` line at 101
	const v2aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		import(
			'x' // c
		);

	// `import()`, block comment, `(` line at 101
	const v3aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		import('x' /* c */);

	// `await import()`, line comment, `(` line at 100
	const v4aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = await import(
		'x' // c
	);

	// `await import()`, line comment, `(` line at 101
	const v5aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		await import(
			'x' // c
		);

	// `await import()`, block comment, `(` line at 100
	const v6aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = await import(
		'x' /* c */
	);

	// `await import()`, block comment, `(` line at 101
	const v7aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		await import('x' /* c */);

	// `await import()`, object pattern, which stays whole, `(` line at 100
	const { v8aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b8 } = await import(
		'x' // c
	);

	// `await import()`, object pattern, which stays whole, `(` line at 101
	const { v9aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b9 } =
		await import(
			'x' // c
		);

	// `require.resolve()`, line comment, `(` line at 100
	const v10aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = require.resolve(
		'x' // c
	);

	// `require.resolve()`, line comment, `(` line at 101
	const v11aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		require.resolve(
			'x' // c
		);

	// `require.resolve()`, block comment, `(` line at 100
	const v12aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = require.resolve(
		'x' /* c */
	);

	// `require.resolve()`, block comment, `(` line at 101
	const v13aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		require.resolve('x' /* c */);

	// Assignment, `(` line at 100
	v14aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = await import(
		'x' // c
	);

	// Assignment, `(` line at 101
	v15aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		await import(
			'x' // c
		);

	// `await import()`, block comment ahead of the path, `(` line at 100
	const v16aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = await import(
		/* c */ 'x'
	);

	// `await import()`, block comment ahead of the path, `(` line at 101
	const v17aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		await import(/* c */ 'x');

	// Block comment ahead of `import`, the call stays whole: line at 100
	const v18aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = await /* c */ import('x');

	// Block comment ahead of `import`, the call stays whole: line at 101
	const v19aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		await /* c */ import('x');

	// `require.resolve()`, block comment ahead of the path, `(` line at 100
	const v20aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = require.resolve(
		/* c */ 'x'
	);

	// `require.resolve()`, block comment ahead of the path, `(` line at 101
	const v21aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		require.resolve(/* c */ 'x');

	// Short names: the `=` hugs
	const s1 = await import(
		'x' // c
	);
	const s2 = require.resolve(
		'x' // c
	);
	const s3 = require.resolve('x' /* c */);
</script>
