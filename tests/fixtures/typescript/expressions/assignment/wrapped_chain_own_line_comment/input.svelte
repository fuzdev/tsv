<script lang="ts">
	// An own-line `//` ahead of a call in a wrapped chain value: the chain breaks at the comment
	// and the head stays on the `=` line, as an unwrapped chain does

	// Unwrapped
	v = x
		// c
		.a();

	// `await`
	v = await x
		// c
		.a();

	// `!`
	v = !x
		// c
		.a();

	// `-`
	v = -x
		// c
		.a();

	// `typeof`
	v = typeof x
		// c
		.a();

	// `yield`, whose operand takes parens
	function* fn() {
		v = yield (
			x
				// c
				.a()
		);
	}

	// Nested wrappers
	v = !(await x
		// c
		.a());

	// Trailing `!`
	v = await x
		// c
		.a()!;

	// Member past a `!`
	v = await x
		// c
		.a()!.b;

	// `!` over the wrapper
	v = (await x
		// c
		.a())!;

	// Call and member heads
	v = await f()
		// c
		.a();

	v = await x.b
		// c
		.a();

	// Computed member
	v = await x
		// c
		[k]();

	// Own-line block ahead of a computed member
	v = await x
		/* c */
		[k]();

	// Compound and chained assignment
	v += await x
		// c
		.a();

	v = w = await x
		// c
		.a();

	// Declarator
	const v1 = await x
		// c
		.a();

	const v2: T = !x
		// c
		.a();

	const { a, b } = await x
		// c
		.a();

	// Property value
	v = {
		keylong: await x
			// c
			.a()
	};

	// Class field
	class A {
		field = !x
			// c
			.a();
	}

	// Curried call past the member chain
	v = await x
		// c
		.a()(k);
</script>
