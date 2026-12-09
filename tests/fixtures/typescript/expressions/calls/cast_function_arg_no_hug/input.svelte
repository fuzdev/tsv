<script lang="ts">
	// What a cast-wrapped function argument does NOT hug: prettier's `couldExpandArg` looks
	// through `as` / `satisfies` / `<T>` but not through `!`, has no class arm, and is never
	// asked of a first or middle argument - and `shouldExpandLastArg` still refuses two last
	// arguments of one node type, or a head argument that breaks.

	// A non-null assertion, bare or under a cast
	fn(
		((e) => {
			a(e);
		})!
	);
	fn(
		((e) => {
			a(e);
		})! as T
	);
	a.b(
		a,
		function () {
			a();
		}!
	);

	// A class expression
	fn(
		class {
			m() {}
		} as T
	);
	new Fn(
		a,
		class {
			m() {}
		} satisfies T
	);

	// The first or a middle argument
	fn(
		((e) => {
			a(e);
		}) as T,
		a
	);
	fn(
		(() => {
			a();
		}) as T,
		100
	);
	fn(
		a,
		function () {
			a();
		} as T,
		b
	);

	// The last two arguments of one node type, and a head argument that breaks
	fn(
		a as A,
		function () {
			a();
		} as T
	);
	fn(
		{ a: 1 } satisfies A,
		function () {
			a();
		} satisfies T
	);
	fn(
		{
			a: 1
		},
		((e) => {
			a(e);
		}) as T
	);
	fn(
		() => {
			a();
		},
		(() => {
			a();
		}) as T
	);

	// Arrow bodies couldExpandArg does not expand: a binary, a member, a call at the end of a
	// curried chain
	fn(
		((a) =>
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) as T
	);
	fn(
		((a) =>
			a.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) as T
	);
	fn(
		((a) => (b) =>
			fn1(
				a,
				b,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			)) as T
	);

	// Bodies that fit stay on one line
	fn(((a) => fn1(a)) as T);
	fn(((a) => (a ? b : c)) as T);
	fn(function () {} as T);
	fn(a, (() => {}) as T);
</script>
