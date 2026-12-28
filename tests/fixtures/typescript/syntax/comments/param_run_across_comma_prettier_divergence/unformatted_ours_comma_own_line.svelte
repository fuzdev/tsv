<script lang="ts">
	// A block comment on a line of its own before the comma and one behind the comma both lead
	// the next parameter, in the author's order
	function fn1(a
	/* c1 */, /* c2 */
	b) {}
	const fn2 = function (a
	/* c1 */, /* c2 */
	b) {};
	const fn3 = (a
	/* c1 */, /* c2 */
	b) => a;
	const obj = {
		m(a
		/* c1 */, /* c2 */
		b) {}
	};
	class A {
		constructor(a
		/* c1 */, /* c2 */
		b) {}
		n(a
		/* c1 */, /* c2 */
		b) {}
		o(a: B
		/* c1 */, /* c2 */
		c: C): void;
		o() {}
	}
	abstract class D {
		abstract p(a: B
		/* c1 */, /* c2 */
		c: C): void;
	}

	// A run on each side of the comma
	function fn4(a
	/* c1 */ /* c2 */, /* c3 */ /* c4 */
	b) {}

	// A comment on the parameter's own line stays before the comma
	function fn5(a /* c1 */
	/* c2 */, /* c3 */
	b) {}

	// Beside a line comment, each on its line
	function fn6(
		a
		// c1
		, /* c2 */
		b
	) {}
	function fn7(
		a
		/* c1 */, // c2
		b
	) {}
	function fn8(
		a
		/* c1 */, /* c2 */ // c3
		b
	) {}
</script>
