<script lang="ts">
	// Two block comments behind one of these keywords, or a type annotation's `:`, join the line
	// of what follows, the second one on a line of its own too
	async function fn1() {
		await /* c1 */

		/* c2 */

		a;
		new /* c1 */

		/* c2 */

		A();
	}

	let b: /* c1 */

	/* c2 */

	B;
	function fn2(
		c: /* c1 */

		/* c2 */

		C
	): /* c1 */

	/* c2 */

	D {}
	interface E {
		e: /* c1 */

		/* c2 */

		F;
	}
	class G {
		g: /* c1 */

		/* c2 */

		H;
		get /* c1 */

		/* c2 */

		h() {
			return 1;
		}
		static /* c1 */

		/* c2 */

		i;
	}

	type J = keyof /* c1 */

	/* c2 */

	K;
	declare const l: unique /* c1 */

	/* c2 */

	symbol;
	type M = readonly /* c1 */

	/* c2 */

	N[];
	type O = typeof /* c1 */

	/* c2 */

	p;
	type Q = R extends infer /* c1 */

	/* c2 */

	S
		? 1
		: 2;
	type T = () => /* c1 */

	/* c2 */

	U;

	for (const v of /* c1 */

	/* c2 */

	w) {
	}
	for (const x in /* c1 */

	/* c2 */

	y) {
	}
	switch (z) {
		case /* c1 */

		/* c2 */

		1:
	}
</script>
