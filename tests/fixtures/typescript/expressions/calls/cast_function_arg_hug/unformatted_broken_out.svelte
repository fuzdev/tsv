<script lang="ts">
	// A function argument wrapped in a cast (`as`, `satisfies`, `<T>`) hugs the call's parens
	// as the bare function does: prettier's `couldExpandArg` looks through the cast. The
	// argument is printed whole, the cast's type staying on the closing line.

	// A lone argument: an identifier callee, `new`, a member callee, a member chain
	fn(
		((e) => {
			a(e);
		}) as T
	);
	fn(
		function () {
			a();
		} satisfies T
	);
	fn(
		<T>function () {
			a();
		}
	);
	fn(
		async function () {
			await a();
		} as unknown as T
	);
	new Fn(
		function () {
			a();
		} as T
	);
	a.b(((e) => {
		a(e);
	}) as T);
	a.b()
		.c()
		.d(((e) => {
			a(e);
		}) as T);

	// The last of several arguments
	fn(
		a,
		((e) => {
			a(e);
		}) as T
	);
	fn(
		a,
		b,
		function () {
			a();
		} satisfies T
	);
	new Fn(
		a,
		((e) => {
			a(e);
		}) as T
	);
	a.b(
		a,
		((e) => {
			a(e);
		}) as T
	);
	a.b()
		.c()
		.d(a, async (e) => {
			await a(e);
		});
	a.b()
		.c()
		.d(
			a,
			(async (e) => {
				await a(e);
			}) as T
		);
	fn(
		a satisfies A,
		function () {
			a();
		} as T
	);

	// Every arrow body couldExpandArg expands: a curried block chain, an object, a call, a
	// conditional - the last two break after `=>`, the cast's `)` closing the body's line
	fn(
		((a) => (b) => {
			a(b);
		}) as T
	);
	fn(
		((a) => ({
			a
		})) as T
	);
	fn(
		((a) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccccccccc)) as T
	);
	fn(
		((a) =>
			a ? bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb : cccccccccccccccccccccccccccccccccccc) as T
	);
	a.b(((a) =>
		a ? bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb : cccccccccccccccccccccccccccccccccccc) as T
	);
	a.b(
		((a) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccccccccc)) as T
	);
	a.b()
		.c()
		.d(
			((a) =>
				fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccccccccc)) as T
		);
	fn(
		a,
		((a) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccccccccc)) as T
	);

	// A signature that breaks breaks inside the hug: under a cast the function's parameters are
	// never flattened, so plain identifiers break where the bare argument drops to its own line
	fn(
		function (
			// c
			a
		) {
			a();
		} as T
	);
	fnAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA(
		function named(paramOne, paramTwo, paramThree, paramFour, paramFive) {
			a();
		} as T
	);
	fn(
		(({ aaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccc, ddddddddddd }) => {
			a();
		}) as T
	);

	// Positions
	const v = fn(
		((e) => {
			a(e);
		}) as T
	);
	v = new Fn(
		function () {
			a();
		} as T
	);
	function g() {
		return fn(
			a,
			((e) => {
				a(e);
			}) as T
		);
	}
	fn1(
		fn(
			((e) => {
				a(e);
			}) as T
		)
	);
	const o = {
		a: fn(
			((e) => {
				a(e);
			}) as T
		)
	};
</script>

<button
	onclick={fn(
		((e) => {
			a(e);
		}) as T
	)}
>
	text
</button>
{fn(
	a,
	function () {
		a();
	} satisfies T
)}
