<script lang="ts">
	// A block comment inside the redundant paren shell around a NESTED conditional type's check
	// type sits in the enclosing branch gap once the shell is stripped, and takes that gap's rules
	// in ONE pass: a glued multi-line block leads the branch at its indent...
	type A<T> = T extends string
		? B
		: /* c1
			   */ Aaa extends Bbb
			? C
			: D;

	// ...and an own-line single-line block collapses with the branch
	type B<T> = T extends string
		? B
		: /* c2 */
			  Aaa extends Bbb
			? C
			: D;

	// The consequent's check-type shell, same rule
	type C<T> = T extends string
		? /* c3
			 */ Aaa extends Bbb
			? C
			: D
		: B;
</script>
