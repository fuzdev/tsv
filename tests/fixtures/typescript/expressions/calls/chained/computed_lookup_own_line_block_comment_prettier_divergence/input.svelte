<script lang="ts">
	// an own-line block before a lookup inside a chain keeps its line, indented with the chain
	const a = fn()
		/* c1 */
		[0].p.m()
		.n((x) => x);
	fn()
		/* c2 */
		[0].p.m()
		.n((x) => x);
	b = abc
		/* c3 */
		[0].p.m()
		.n((x) => x);
	const c = this.a
		/* c4 */
		[k].b.m()
		.n((x) => x);
	const d = a
		.b()
		.c()
		/* c5 */
		[0].p.m()
		.n((x) => x);
	const e = fn()[0]
		/* c6 */
		[1].p.m()
		.n((x) => x);
	const f = fn()
		/* c7 */
		[0]!.p.m()
		.n((x) => x);
	fn3(
		fn4(
			fn()
				/* c8 */
				[0].p.m()
				.n((x) => x)
		)
	);
	const o = {
		a: fn()
			/* c9 */
			[0].p.m()
			.n((x) => x)
	};
	function fn5() {
		return (
			fn()
				/* c10 */
				[0].p.m()
				.n((x) => x)
		);
	}
	// a member tail after the lookup
	const g = fn()
		/* c11 */
		[0].p.q;
	// the comment keeps a head from merging with the lookup's call, as in prettier
	const h = abc
		/* c12 */
		[k]()
		.m()
		.n((x) => x);
	// the line-comment twins print the same way
	const i = fn()
		// c14
		[0].p.m()
		.n((x) => x);
	const j = abc
		// c15
		[k]()
		.m()
		.n((x) => x);
	// a lookup followed only by a call, and a merge refused past a later group
	fn()
		/* c17 */
		[0]();
	abc
		/* c18 */
		[k]
		// c19
		.m()
		.n();
	// a value whose chain breaks at the comment hugs its `=`, as prettier's does
	const m = abc
		/* c21 */
		[k]();
	// a comment inside the brackets is the lookup's own: it opens no group
	const l = fn() /* t1 */[/* c20 */ 0]
		.p.m()
		.n((x) => x);
	// a lookup at the end of the chain, under a `!` too, keeps the end-of-chain layout
	const k =
		fn()
		/* c16 */
		[0]!;
</script>

{fn()
	/* c13 */
	[0].p.m()
	.n((x) => x)}
