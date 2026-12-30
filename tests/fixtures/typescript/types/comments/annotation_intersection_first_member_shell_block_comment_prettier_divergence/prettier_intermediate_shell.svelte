<script lang="ts">
	// a block comment on its own line in the parens around the first member of an
	// intersection: the parens go, and the comment keeps its place after the `:`

	// a parameter
	function f(
		p: /* c */
		A &
			B
	) {}

	// a rest parameter
	function g(
		...p: /* c */
		A &
			B
	) {}

	// a destructured parameter
	function h({
		a
	}: /* c */
	A &
		B) {}

	// an index signature
	interface I {
		[k: string]: /* c */
		A &
			B;
	}

	// a comment ahead of the shell is in the same gap
	function j(
		p: /* b */ /* c */
		A &
			B
	) {}

	// the shell is around the first member's object type
	function k(
		p: /* c */
		{ x: X }['x'] &
			B
	) {}
</script>
