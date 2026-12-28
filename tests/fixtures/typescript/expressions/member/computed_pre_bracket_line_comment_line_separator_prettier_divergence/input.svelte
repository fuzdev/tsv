<script lang="ts">
	const a = arr // c1
		[i];
	const b = arr // c2
		?.[i];
	const c = arr // c3
		['k'];

	// a later lookup, and one behind a call
	const d = arr
		[i] // c4
		[j];
	const e = arr
		.fn() // c5
		[i];
	const f = arr // c6
		[i].fn();

	// a block comment beside the line comment
	const g = arr /* c7 */ // c8
		[i];
	const h = arr // c9
		/* c10 */ [i];

	// a kept pair
	const k = (arr as T) // c11
		[i];

	// the comment past the `?.`, and one inside a stripped pair
	const l = arr // c14
		?.[i];
	const m = arr // c15
		[i];

	// an assignment's target, and an operand of `return`
	arr // c12
		[i] = 1;
	function fn() {
		return arr // c13
			[i];
	}
</script>
