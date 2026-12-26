<style>
	div {
		/* 100 columns: the first function stays flat and the rest wraps */
		background: max(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1px, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
			2px 3px;
		/* 101 columns: the function drops to a line of its own, and the rest follows it there */
		background: max(
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1px,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			)
			2px 3px;
		/* an operator counts with the function: at 100 columns it stays flat */
		background: max(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1px, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) *
			2 1px;
		/* 101 columns: it drops, its operator with it */
		background: max(
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1px,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			) *
			2 1px;
		/* exactly 100 columns on a line of its own: it stays flat there and the rest wraps */
		background: max(
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1px,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			)
			2px;
		/* calc() */
		width: calc(
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			)
			1px;
		/* a custom property */
		--prop: max(
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			)
			1px;
	}
</style>
