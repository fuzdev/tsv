<style>
	div {
		/* a last row ending in a function: 100 chars with its `;` - stays on its line */
		grid-template-columns:
			[a] 1fr
			[b] minmax(1rem, ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc);
		/* 101 chars - the function breaks */
		grid-template-columns:
			[a] 1fr
			[b] minmax(
				1rem,
				cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			);
		/* 100 chars with `!important` - stays on its line */
		grid-template-columns:
			[a] 1fr
			[b] minmax(1rem, cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc) !important;
		/* 101 chars - the function breaks */
		grid-template-columns:
			[a] 1fr
			[b] minmax(
				1rem,
				ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			) !important;
		/* a function behind a slash: 100 chars stays on its line */
		grid-template:
			'a' 1fr
			/ minmax(1rem, ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc);
		/* 101 chars - the function breaks */
		grid-template:
			'a' 1fr
			/ minmax(
				1rem,
				cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			);
		/* a last row ending in a group glued to its operator: 100 chars stays on its line */
		grid:
			[a] 1fr
			a/(1px + ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc);
		/* 101 chars - the group breaks */
		grid:
			[a] 1fr
			a/(
				1px + cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			);
		/* 100 chars with `!important` - stays on its line */
		grid:
			[a] 1fr
			a/(1px + cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc) !important;
		/* 101 chars - the group breaks */
		grid:
			[a] 1fr
			a/(
				1px + ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			) !important;
		/* a last row ending in a function glued to its sign: 100 chars stays on its line */
		grid:
			[a] 1fr
			100%-minmax(1rem, cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc);
		/* 101 chars - the function breaks */
		grid:
			[a] 1fr
			100%-minmax(
				1rem,
				ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			);
		/* 100 chars with `!important` - stays on its line */
		grid:
			[a] 1fr
			100%-minmax(1rem, ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc) !important;
		/* 101 chars - the function breaks */
		grid:
			[a] 1fr
			100%-minmax(
				1rem,
				cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			) !important;
		/* no `;` ends an inner row: its function takes the whole 100 */
		grid-template-columns:
			minmax(1rem, cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc)
			[a] 1fr;
	}
</style>
