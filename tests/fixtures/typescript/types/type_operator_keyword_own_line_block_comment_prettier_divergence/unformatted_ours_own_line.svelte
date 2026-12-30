<script lang="ts">
	// A single-line block comment between a prefix type operator and its operand is
	// inline; the own-line authoring (unformatted_ours_own_line) collapses to this.

	// keyof
	type A = keyof
		/* a */
		B;

	// typeof (a TypeQuery node)
	type B = typeof
		/* b */
		x;

	// readonly
	type C = readonly
		/* c */
		string[];

	// a redundant paren pair around the operand: it strips, and a comment after the
	// operand stays there
	type D = keyof (
		/* d1 */
		E /* d2 */
	);
	type F = readonly (
		/* f1 */
		G[] /* f2 */
	);
</script>
