<script lang="ts">
	// A block comment on a line of its own before the comma and one behind the comma both lead
	// the next parameter, in the author's order
	function fn1(a /* c2 */, /* c1 */ b) {}
	const fn2 = function (a /* c2 */, /* c1 */ b) {};
	const fn3 = (a /* c2 */, /* c1 */ b) => a;
	const obj = {
		m(a /* c2 */, /* c1 */ b) {}
	};
	class A {
		constructor(a /* c2 */, /* c1 */ b) {}
		n(a /* c2 */, /* c1 */ b) {}
		o(a: B /* c2 */, /* c1 */ c: C): void;
		o() {}
	}
	abstract class D {
		abstract p(a: B /* c2 */, /* c1 */ c: C): void;
	}

	// A run on each side of the comma
	function fn4(a /* c3 */ /* c4 */, /* c1 */ /* c2 */ b) {}

	// A comment on the parameter's own line stays before the comma
	function fn5(a /* c1 */ /* c3 */, /* c2 */ b) {}

	// Beside a line comment, each on its line
	function fn6(
		a /* c2 */,
		// c1
		b
	) {}
	function fn7(
		a, // c2
		/* c1 */ b
	) {}
	function fn8(
		a /* c2 */, // c3
		/* c1 */ b
	) {}
</script>
