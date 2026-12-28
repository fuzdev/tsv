<script lang="ts">
	// declarators
	let a = 1; // comment1
	let b: T = 1; // comment2
	const {
		c
	} = // comment3
		x;
	let d = 1, // comment4
		e = 2; // comment5

	// a comment early in its gap, and one late in it
	let f = 1; // c6
	let g = 1; // c7

	// a block comment beside the line comment
	let h = /* c8 */ 1; // comment9
	let i = /* c11 */ 1; // comment10

	// a `for` head
	for (
		let j = 1; // comment12
		;
	) {}

	class A {
		k = 1; // comment13
		l: T = 1; // comment14
	}

	enum E {
		M = 1 // comment15
	}

	type N = // comment16
		T;
	type O<T> = // comment17
		T;

	// binding defaults: a parameter, an array element, a shorthand and a renamed property
	function fn(
		p = 1 // comment18
	) {}
	const [
		q = 1 // comment19
	] = x;
	const {
		r = 1 // comment20
	} = x;
	const {
		s: t = 1 // comment21
	} = x;
</script>
