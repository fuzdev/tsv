<script lang="ts">
	// a type a lone pair would turn into parameters takes a tight pair inside the outer one
	x = (
		a
	): a is (
		(C) // x1
	) => 1;

	x = (
		a
	): a is (
		(C) /* x2
		 */
	) => 1;

	x = (
		a
	): asserts a is (
		(C) // x3
	) => 1;

	x = (
		a
	): a is (
		({ b: C }) // x4
	) => 1;

	x = (
		a
	): a is (
		(string) // x5
	) => 1;

	// a pair around a member down the edge gives way to the outer one
	x = (
		a
	): a is (
		A | B // x6
	) => 1;

	x = (
		a
	): a is (
		A | B /* x7
		 */
	) => 1;

	x = (
		a
	): asserts a is (
		A & B // x8
	) => 1;

	// a type a `(` cannot misread keeps the outer pair alone
	x = (
		a
	): a is (
		G<T> // x9
	) => 1;

	x = (
		a
	): a is (
		C[] /* x10
		 */
	) => 1;

	// with no line break ahead of the `=>` to hold, every pair strips
	x = (a): a is C /* x11 */ => 1;
</script>
