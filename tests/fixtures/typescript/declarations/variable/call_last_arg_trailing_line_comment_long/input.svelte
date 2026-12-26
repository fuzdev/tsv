<script lang="ts">
	// A call value whose last argument is trailed by a `//` is no break point of its own: when the
	// line up to `(` is over width, the `=` breaks

	// Declarator, `(` line at 100
	const v1aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = f(
		aaaa // c
	);

	// Declarator, `(` line at 101
	const v2aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		f(
			aaaa // c
		);

	// Several arguments, `(` line at 100
	const v3aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = f(
		{ k: v },
		w // c
	);

	// Several arguments, `(` line at 101
	const v4aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		f(
			{ k: v },
			w // c
		);

	// Own-line comment, `(` line at 100
	const v5aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = f(
		aaaa
		// c
	);

	// Own-line comment, `(` line at 101
	const v6aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		f(
			aaaa
			// c
		);

	// Member callee, `(` line at 100
	const v7aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = obj.f(
		aaaa // c
	);

	// Member callee, `(` line at 101
	const v8aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		obj.f(
			aaaa // c
		);

	// Optional call, `(` line at 100
	const v9aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = f?.(
		aaaa // c
	);

	// Optional call, `(` line at 101
	const v10aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		f?.(
			aaaa // c
		);

	// Object pattern, which stays whole, `(` line at 100
	const { v11aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b11 } = f(
		aaaa // c
	);

	// Object pattern, which stays whole, `(` line at 101
	const { v12aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b12 } =
		f(
			aaaa // c
		);

	// Array pattern, which stays whole, `(` line at 100
	const [v13aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b13] = f(
		aaaa // c
	);

	// Array pattern, which stays whole, `(` line at 101
	const [v14aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b14] =
		f(
			aaaa // c
		);

	// Type annotation, which stays whole, `(` line at 100
	const v15aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Aaaa<B, C> = f(
		aaaa // c
	);

	// Type annotation, which stays whole, `(` line at 101
	const v16aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Aaaa<B, C> =
		f(
			aaaa // c
		);

	// Assignment, `(` line at 100
	v17aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = f(
		aaaa // c
	);

	// Assignment, `(` line at 101
	v18aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		f(
			aaaa // c
		);
</script>
