<style>
	div {
		/* a comment in the last function, which ends a value that breaks into rows: 100 columns */
		grid-template-columns:
			[a] 1fr
			minmax(1rem, /* c */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		/* 101 columns: the function opens on its own row */
		grid-template-columns:
			[a] 1fr
			minmax(
				1rem,
				/* c */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			);
		/* `!important` counts with it: 100 columns */
		grid-template-columns:
			[a] 1fr
			minmax(1rem, /* c */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) !important;
		/* 101 columns */
		grid-template-columns:
			[a] 1fr
			minmax(
				1rem,
				/* c */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			) !important;
		/* a comment before the function: 100 columns */
		grid-template-columns:
			1fr /* c */
			minmax(1rem, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		/* 101 columns */
		grid-template-columns:
			1fr /* c */
			minmax(
				1rem,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			);
		/* a function between two tracks: 100 columns */
		grid-template-columns:
			1fr
			minmax(1rem, /* c */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
			2fr;
		/* 101 columns */
		grid-template-columns:
			1fr
			minmax(
				1rem,
				/* c */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			)
			2fr;
		/* the grid shorthand */
		grid:
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa /
			minmax(
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
				/* c */ cccccccccccccccccccccccccccccccccccccccccccccccccc
			);
	}
</style>
