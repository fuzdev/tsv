<script lang="ts">
	// a type a lone pair would turn into parameters takes a tight pair inside the outer one
	x = (
		a
	): a is C => 1; // x1

	x = (
		a
	): a is C /* x2
	 */ => 1;

	x = (
		a
	): asserts a is C => 1; // x3

	x = (
		a
	): a is { b: C } => 1; // x4

	x = (
		a
	): a is string => 1; // x5

	// a pair around a member down the edge gives way to the outer one
	x = (
		a
	): a is A | B => 1; // x6

	x = (
		a
	): a is A | B /* x7
	 */ => 1;

	x = (
		a
	): asserts a is A & B => 1; // x8

	// a type a `(` cannot misread keeps the outer pair alone
	x = (
		a
	): a is G<T> => 1; // x9

	x = (
		a
	): a is C[] /* x10
	 */ => 1;

	// with no line break ahead of the `=>` to hold, every pair strips
	x = (a): a is C /* x11 */ => 1;
</script>
