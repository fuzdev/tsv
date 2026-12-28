<script lang="ts">
	// Two block comments each on a line of its own join their branch when the conditional
	// type fits on one line
	type A = B extends C
		? /* c1 */
			/* c2 */
			D
		: E;
	type F = G extends H
		? I
		: /* c1 */
			/* c2 */
			J;

	// Contrast - a conditional type that breaks keeps their lines
	type K =
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa extends bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			? /* c1 */
				/* c2 */
				L
			: M;
</script>
