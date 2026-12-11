<script lang="ts">
	// a `//` on a mapped type's `{` line stays there, as at the type literal, and a
	// directive there is inert in either spelling — the signature formats normally
	type A = {
		// c
		[K in T]: V | W;
	};
	type B = {
		// prettier-ignore
		[K in T]: V   |   W;
	};
	type C = {
		/* prettier-ignore */
		[K in T]: V   |   W;
	};
</script>
