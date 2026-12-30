<script lang="ts">
	// a single-line block comment on its own line in the parens at the start of a
	// constraint or default: the parens go, and the comment prints once, after the keyword

	// the shell is the bound: its trailing comment goes with it
	type A<
		T extends /* c */
		U /* d */
	> = T;

	// and a default's
	type B<
		T = /* c */
		U /* d */
	> = T;

	// the shell is around an array's element
	type C<
		T extends /* c */
		U[]
	> = T;

	// an indexed access's object
	type D<
		T = /* c */
		U['k']
	> = T;

	// an intersection's first member
	type E<
		T extends /* c */
		U &
			V
	> = T;

	// a union hangs with the comment ahead of it
	type F<
		T extends
			/* c */
			U | V /* d */
	> = T;
</script>
