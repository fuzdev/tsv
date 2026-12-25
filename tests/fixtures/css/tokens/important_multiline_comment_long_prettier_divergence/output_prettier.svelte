<style>
	div {
		/* the comment's newline breaks nothing around it */
		filter: fn(aaa, bbb) !important /* c
		d */;
		will-change: aaa, bbb !important /* c
		d */;
		margin: aaa fn(bbb) !important /* c
		d */;
		background:
			top left,
			fn(aaa) !important /* c
		d */;
		grid-template-columns:
			[a] 1fr
			[b] minmax(1rem, 2rem) !important /* c
		d */;
		/* the comment's first line ends at 100 chars - the function stays inline */
		filter: fn(
			aaa,
			bbb,
			cccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		) !important /* c
		d */;
		/* 101 chars - the function breaks */
		filter: fn(
			aaa,
			bbb,
			ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		) !important /* c
		d */;
		/* a comment inside the function too: 100 chars stays inline */
		filter: fn(
			/* c */ bbb,
			ccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		) !important /* c
		d */;
		/* 101 chars - the function breaks */
		filter: fn(
			/* c */ bbb,
			cccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		) !important /* c
		d */;
		/* the comment's first line ends at 100 chars - the list stays inline */
		will-change:
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb !important /* c
		d */;
		/* 101 chars - the list breaks after the colon */
		will-change:
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb !important /* c
		d */;
	}
</style>
