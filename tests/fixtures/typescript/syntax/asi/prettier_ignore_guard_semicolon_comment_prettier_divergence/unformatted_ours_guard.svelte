<script lang="ts">
	// a comment after the `;` stays below the directive, which freezes the statement after both
	fn(a);
	// prettier-ignore
	; // c1
	[a,   b].forEach(fn);

	// the block spelling
	fn(a);
	// prettier-ignore
	; /* c2 */
	[a,   b].forEach(fn);

	// a class property's value parens hold one comment and a second follows the `)`
	class A {
		a = (
			1
			// c3
		) /* c4 */
		// prettier-ignore
		;[b]   = 2
	}
</script>
