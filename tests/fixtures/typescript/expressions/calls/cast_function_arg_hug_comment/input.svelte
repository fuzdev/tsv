<script lang="ts">
	// A comment inside a cast-wrapped function argument - between the function and its `as`, in
	// the type, after a `<T>` - attaches to neither end of the argument, so the argument still
	// hugs. A comment leading or trailing the whole cast refuses the hug.

	// Between the function and `as` / `satisfies`, a lone argument and the last of two
	fn(((e) => {
		a(e);
	}) /* c */ as T);
	new Fn(function () {
		a();
	} /* c */ satisfies T);
	fn(a, ((e) => {
		a(e);
	}) /* c */ as T);
	a.b(a, ((e) => {
		a(e);
	}) /* c */ as T);

	// Before the type, and after the `>` of an angle-bracket assertion
	fn(((e) => {
		a(e);
	}) as /* c */ T);
	fn(<T>/* c */ function () {
		a();
	});
	new Fn(a, <T>/* c */ function () {
		a();
	});

	// Inside the function's own signature and body
	fn(function (/* c */ a) {
		a();
	} as T);
	fn(((e) => {
		// c
	}) as T);

	// Leading or trailing the whole cast: every argument goes on its own line
	fn(
		/* c */ ((e) => {
			a(e);
		}) as T
	);
	fn(
		((e) => {
			a(e);
		}) as T /* c */
	);
	fn(
		((e) => {
			a(e);
		}) as T // c
	);
	fn(
		a,
		// c
		((e) => {
			a(e);
		}) as T
	);
</script>
