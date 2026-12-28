<script lang="ts">
	// A directive on a line of its own inside a cast sequence's pair freezes the sequence
	const a1 = (
		// prettier-ignore
		a   +   1, b
	) as A;
	const a2 = (
		/* prettier-ignore */
		a   +   1, b
	) satisfies A;

	// Below another comment
	const a3 = (
		/* c1 */
		(
			// prettier-ignore
			a   +   1), b
	) as A;

	// A pair around the first operand, inside the frozen sequence, prints as written
	const a4 = (
		// prettier-ignore
		(/* c2 */ (a)), b
	) as A;

	// CONTROL: a comment that is no directive freezes nothing
	const b1 = (
		// c3
		a   +   1, b
	) as A;

	// A pair around the last operand prints as written too, its comment once
	const a5 = (
		// prettier-ignore
		a   +   1, (b /* c4 */)
	) as A;
</script>
