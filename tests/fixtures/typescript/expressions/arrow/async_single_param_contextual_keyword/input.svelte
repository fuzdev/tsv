<script lang="ts">
	// The bare single parameter of an async arrow may be a contextual keyword; both
	// formatters normalize it to the parenthesized form (arrowParens: always)
	const fn1 = async (from) => from;
	const fn2 = async (as) => as;
	const fn3 = async (satisfies) => satisfies;
	const fn4 = async (async) => async;
	const fn5 = async (any) => any;
	const fn6 = async (bigint) => bigint;
	const fn7 = async (boolean) => boolean;
	const fn8 = async (never) => never;
	const fn9 = async (number) => number;
	const fn10 = async (object) => object;
	const fn11 = async (string) => string;
	const fn12 = async (symbol) => symbol;
	const fn13 = async (undefined) => undefined;
	const fn14 = async (unknown) => unknown;

	// comment before the arrow
	const commented = async (from) /* c */ => 1;

	// call argument
	fn(async (from) => await from);

	// conditional consequent
	const cond = a ? async (from) => b : c;

	// for head
	for (async (as) => 1; ;) {}

	// statement head
	async (from) => 1;

	// a line break after `async` leaves a name and a separate arrow
	const j = async;
	(from) => 1;
</script>
