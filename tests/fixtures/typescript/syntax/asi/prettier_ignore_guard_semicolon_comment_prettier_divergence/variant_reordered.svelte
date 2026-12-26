<script lang="ts">
	// a comment after the `;` stays below the directive, which freezes the statement after both
	fn(a); // c1
	// prettier-ignore
	[a,   b].forEach(fn);

	// the block spelling
	fn(a); /* c2 */
	// prettier-ignore
	[a,   b].forEach(fn);
</script>
