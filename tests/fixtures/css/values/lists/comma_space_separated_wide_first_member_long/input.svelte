<style>
	div {
		/* an element's first member at exactly 100 columns stays on the element's line */
		transition:
			opacity 1s,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
				2s;
		/* 101 columns: the member overruns on the element's own line, the rest wraps beneath it */
		transition:
			opacity 1s,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
				2s;
		/* the first element, and a middle one */
		transition:
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				2s,
			opacity 1s;
		transition:
			opacity 1s,
			ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
				2s,
			color 1s;
		/* a function member at 100 and 101 columns */
		mask:
			none,
			url(data:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd)
				no-repeat;
		mask:
			none,
			url(data:eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee)
				no-repeat;
	}
</style>
