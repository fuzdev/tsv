<script lang="ts">
	// A `>` in a computed key closes no list
	const fn1 = <T extends { [a > b]: A }>(c: T) => c;

	// A `<` in a computed key opens none
	const fn2 = <T extends { [a < b]: A }>(c: T) => c;

	// In a default
	const fn3 = <T = { [a > b]: A }, U = B>(c: T, d: U) => c;

	// Ahead of a second type parameter
	const fn4 = <T extends { [a < b]: A }, U>(c: T, d: U) => c;

	// Async generic arrow
	const fn5 = async <T extends { [a > b]: A }>(c: T) => c;
	const fn6 = async <T extends { [a < b]: A }>(c: T) => c;
</script>
