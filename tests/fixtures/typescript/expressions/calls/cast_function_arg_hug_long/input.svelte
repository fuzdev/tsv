<script lang="ts">
	// A cast-wrapped function argument hugs while the hugged line fits. A column later it breaks
	// what it can inside the hug - under a cast the parameters are never flattened - and with
	// nothing left to break, every argument goes on its own line.

	// A lone `function` with no parameters: hugged at 100, broken out at 101.
	fnAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA(function () {
		a();
	} as T);
	fnAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA(
		function () {
			a();
		} as T
	);

	// A lone arrow: hugged at 100, its parameter list broken at 101.
	fnAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA(((e) => {
		a(e);
	}) as T);
	fnAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA(((
		e
	) => {
		a(e);
	}) as T);

	// The last of two arguments of a `new`: hugged at 100, broken out at 101.
	new FnAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA(a, function () {
		a();
	} satisfies T);
	new FnAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA(
		a,
		function () {
			a();
		} satisfies T
	);

	// The last of two arguments of a member call: hugged at 100, its parameter list broken at 101.
	a.b(aAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA, ((e) => {
		a(e);
	}) as T);
	a.b(aAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA, ((
		e
	) => {
		a(e);
	}) as T);

	// Plain identifier parameters: flat at 100, broken inside the hug at 101.
	fnAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA(function named(paramOne, paramTwo, paramThree, paramFour) {
		a();
	} as T);
	fnAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA(function named(
		paramOne,
		paramTwo,
		paramThree,
		paramFour
	) {
		a();
	} as T);

	// An empty function: its type, flat at 100, breaks inside the hug at 101.
	fn(function () {} as Record<string, AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA | B>);
	fn(function () {} as Record<
		string,
		AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA | B
	>);

	// The closing line is not measured: at 100 and at 101 the argument stays hugged.
	fn(((e) => {
		a(e);
	}) as TAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA);
	fn(((e) => {
		a(e);
	}) as TAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA);
</script>
