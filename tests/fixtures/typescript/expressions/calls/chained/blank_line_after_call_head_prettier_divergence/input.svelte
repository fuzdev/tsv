<script lang="ts">
	// a blank line after a chain's head call is kept, as after every other head
	const a = fn()

		.b((x) => x)
		.c((y) => y)
		.d();
	fn()

		.b((x) => x)
		.c((y) => y)
		.d();
	a = fn!()

		.b((x) => x)
		.c((y) => y)
		.d();
	fn3(
		fn4(
			fn<T>()

				.b((x) => x)
				.c((y) => y)
				.d()
		)
	);
	const o = {
		a: fn?.()

			.b((x) => x)
			.c((y) => y)
			.d()
	};
	function f() {
		return fn()

			.b((x) => x)
			.c((y) => y)
			.d();
	}
	// above an own-line comment
	fn()

		// c1
		.b((x) => x)
		.c((y) => y)
		.d();
	fn()

		/* c2 */
		.b((x) => x)
		.c((y) => y)
		.d();
	fn()

		/* c3 */
		[0].b((x) => x)
		.c((y) => y)
		.d();
	// the heads after which both formatters keep the blank
	fn()()

		.b((x) => x)
		.c((y) => y)
		.d();
	new A()

		.b((x) => x)
		.c((y) => y)
		.d();
	a.fn()

		.b((x) => x)
		.c((y) => y)
		.d();
</script>

{fn()

	.b((x) => x)
	.c((y) => y)
	.d()}
