<script lang="ts">
	// A line comment that ends a pair the output keeps prints inside the pair, so a block ending
	// the comma's line stays there
	type A = [
		(
			| B
			| C // c1
		)[] /* c2 */,
		D
	];
	type E = [
		(
			F | G // c1
		)['k'] /* c2 */,
		H
	];
	type I = [
		keyof (
			J | K // c1
		) /* c2 */,
		L
	];
	type M = [
		(
			N | O // c1
		)? /* c2 */,
		P?
	];
	const a = [
		b as (
			| Q
			| R // c1
		)[] /* c2 */,
		c
	];

	// The pair a sequence body takes
	const d = [
		() => (
			e,
			f // c1
		) /* c2 */,
		g
	];

	// Behind an item that holds such a pair and ends on a multi-line comment
	type S = [
		[
			(
				| T
				| U // c1
			)[],
			V /* c2
c2 */
		] /* c3 */,
		W
	];
</script>
