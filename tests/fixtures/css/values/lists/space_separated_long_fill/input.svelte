<style>
	div {
		/* Wrapped line 100 chars */
		box-shadow: var(--a)
			color-mix(in hsl, var(--b) var(--c, var(--d0000000000000000000000000000000000)), transparent);

		/* Wrapped line 102 chars - the function breaks */
		box-shadow: var(--a)
			color-mix(
				in hsl,
				var(--b) var(--c, var(--d000000000000000000000000000000000000)),
				transparent
			);
	}
</style>
