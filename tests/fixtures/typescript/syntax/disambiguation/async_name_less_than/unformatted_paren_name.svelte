<script lang="ts">
	// Right operand of each kind
	const s1 = (async) < a;
	const s2 = (async) < 1;
	const s3 = (async) < 'a';
	const s4 = (async) < -a;
	const s5 = (async) < [a];
	const s6 = (async) < a.b;
	const s7 = (async) < a();
	const s8 = (async) < typeof a;

	// Operators behind the right operand
	const s9 = (async) < a && b > c;
	const s10 = (async) < a + 1;
	const s11 = (async) < a === b;

	// A comparison chain
	const s12 = ((async) < a) > b;

	// As arguments and elements
	fn((async) < a);
	fn((async) < a, b);
	fn((async) < a, b > c);
	const s13 = [(async) < a, (async) < b];
	const s14 = { a: (async) < b, c };

	// Type arguments across the comma
	fn(async<a, b>(c));

	// An arrow function across the comma
	fn(async <T, U>(c) => d);

	// Ahead of a `>` with an arrow function behind it
	const s15 = (async) < 1 ? a > b : (c) => d;
	const s16 = (async) < class extends A {} ? b > c : (d) => e;

	// Ahead of a generic arrow function in the next statement
	const s17 = (async) < a;
	const fn1 = <T, U>(b: T) => c;

	// Statement heads
	if ((async) < a) {
	}
	while ((async) < a) {}
	for ((async) < a; ;) {}
	switch ((async) < a) {
		case (async) < b:
	}

	// Other `<`-led operators
	const s18 = (async) <= a;
	const s19 = (async) << a;

	// Default parameter and class field
	const fn2 = (a = (async) < b) => a;
	class A {
		a = (async) < b;
	}
</script>

{(async) < a}
{#if (async) < a}text{/if}
<div data-attr={(async) < a}></div>
