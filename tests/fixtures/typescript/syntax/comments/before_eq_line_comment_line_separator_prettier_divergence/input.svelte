<script lang="ts">
	// declarators
	let a // comment1
		= 1;
	let b: T // comment2
		= 1;
	const { c } // comment3
		= x;
	let d // comment4
			= 1,
		e // comment5
			= 2;

	// a comment early in its gap, and one late in it
	let f // c6
		= 1;
	let g // c7
		= 1;

	// a block comment beside the line comment
	let h /* c8 */ // comment9
		= 1;
	let i // comment10
		/* c11 */ = 1;

	// a `for` head
	for (
		let j // comment12
			= 1;
		;
	) {}

	class A {
		k // comment13
			= 1;
		l: T // comment14
			= 1;
	}

	enum E {
		M // comment15
			= 1
	}

	type N // comment16
		= T;
	type O<T> // comment17
		= T;

	// binding defaults: a parameter, an array element, a shorthand and a renamed property
	function fn(
		p // comment18
			= 1
	) {}
	const [
		q // comment19
			= 1
	] = x;
	const {
		r // comment20
			= 1
	} = x;
	const {
		s: t // comment21
			= 1
	} = x;
</script>
