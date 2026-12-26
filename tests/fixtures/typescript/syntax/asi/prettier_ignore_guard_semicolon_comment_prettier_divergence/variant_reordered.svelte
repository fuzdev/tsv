<script lang="ts">
	// a comment after the `;` stays below the directive, which freezes the statement after both
	fn(a); // c1
	// prettier-ignore
	[a,   b].forEach(fn);

	// the block spelling
	fn(a); /* c2 */
	// prettier-ignore
	[a,   b].forEach(fn);

	// a class property's value parens hold one comment and a second follows the `)`
	class A {
		a = 1; /* c4 */
		// c3
		// prettier-ignore
		[b]   = 2;
	}
</script>
