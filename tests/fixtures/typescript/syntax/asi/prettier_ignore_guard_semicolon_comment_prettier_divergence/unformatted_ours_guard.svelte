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
</script>
