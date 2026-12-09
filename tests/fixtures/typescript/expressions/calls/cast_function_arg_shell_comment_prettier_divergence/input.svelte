<script lang="ts">
	// A comment inside the parens an arrow needs under a cast stays inside them, and the
	// argument still hugs: printed after that `(`, the comment leads nothing.

	// The arrow's required parens, a glued block: lone and last of two, on each callee
	fn((/* c */ (e) => {
		a(e);
	}) as T);
	fn(a, (/* c */ (e) => {
		a(e);
	}) as T);
	new Fn((/* c */ (e) => {
		a(e);
	}) satisfies T);
	a.b((/* c */ (e) => {
		a(e);
	}) as T);
	a.b(a, (/* c */ (e) => {
		a(e);
	}) as T);

	// The same parens holding a `//`, and a redundant shell around a `function` that tsv keeps
	// for its comments: a `//`, an own-line block, a run of blocks, a multi-line block, a
	// trailing `//`
	fn(( // c
		(e) => {
			a(e);
		}
	) as T);
	a.b(( // c
		(e) => {
			a(e);
		}
	) as T);
	fn(( // c
		function () {
			a();
		}
	) as T);
	fn((
		/* c */
		function () {
			a();
		}
	) as T);
	fn((
		/* a */ /* b */ function () {
			a();
		}
	) as T);
	fn((
		/* c
d */ function () {
			a();
		}
	) as T);
	fn((
		function () {
			a();
		} // c
	) as T);

	// A redundant shell a glued block does not keep: the comment leads the argument, and the
	// arguments break out, as prettier's fixed point does
	fn(
		/* c */ function () {
			a();
		} as T
	);
	fn(
		a,
		/* c */ function () {
			a();
		} as T
	);
	new Fn(
		/* c */ function () {
			a();
		} satisfies T
	);
	a.b(
		a,
		/* c */ function () {
			a();
		} as T
	);
	fn(
		/* c */ function () {
			a();
		} as A as B
	);
	fn(
		/* c */ function () {
			a();
		} satisfies A as B
	);
	new Fn(
		/* c */ function () {
			a();
		} as A as B
	);
	fn(
		/* c */ {
			a: 1
		} as T
	);
	a.b(
		/* c */ {
			a: 1
		} as T
	);
</script>
