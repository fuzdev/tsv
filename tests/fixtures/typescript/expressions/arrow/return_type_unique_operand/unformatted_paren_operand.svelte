<script lang="ts">
	// `symbol` as the operand
	const fn1 = (): unique (symbol) => a;

	// Async arrow
	const fn2 = async (): unique (symbol) => a;

	// Generic arrow
	const fn3 = <T extends A>(a: T): unique (symbol) => a;

	// Array of the operator's type
	const fn4 = (): unique (symbol)[] => a;

	// A union member
	const fn5 = (): A | unique (symbol) => a;

	// A union as the operand keeps its parens
	const fn6 = (): unique (A | B) => a;

	// A comment ahead of the operand
	const fn7 = (): unique /* c */ (symbol) => a;

	// In a conditional's consequent
	const s1 = a ? (b): unique (symbol) => c : d;

	// `unique` as a function's name in a conditional's alternate
	const s2 = a ? (b) : unique(c);
	const s3 = a ? (b, c) : unique(d) ? (e) => f : g;
	const s4 = a ? (b, c) : unique(d, (e) => f);
</script>
