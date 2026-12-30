<script lang="ts">
	// A single-line block comment behind a spread's `...` collapses inline, whether written
	// glued to the dots or on a line of its own

	// a call, a constructor call, an array
	fn(
		.../* c */
		a
	);
	new Foo(
		.../* c */
		a
	);
	const b = [
		.../* c */
		a
	];

	// among other arguments, and in a chain
	fn(
		d,
		.../* c */
		a,
		e
	);
	foo
		.bar()
		.baz(
			.../* c */
			a
		)
		.qux();

	// an argument that needs parentheses, and one written in parentheses
	fn(
		.../* c */
		(f ?? g)
	);
	fn(
		.../* c */
		a
	);

	// a JSDoc cast and a bundler annotation
	fn(
		.../** @type {T} */
		(f || g)
	);
	fn(
		.../* @__PURE__ */
		bar()
	);

	// a second comment that leads the argument
	fn(
		.../* c */
		/* d */ a
	);

	// a comment that ends its line keeps the argument below it: a second one on its own line, a
	// JSDoc cast's among them, a multi-line one, a line comment
	fn(
		.../* c */
		/* d */
		a
	);
	fn(
		.../* c */
		/** @type {T} */
		(f || g)
	);
	fn(
		.../* c
		d */
		a
	);
	fn(
		...// c
		a
	);
</script>
