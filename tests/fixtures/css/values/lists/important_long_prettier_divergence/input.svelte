<style>
	div {
		/* 100 chars with `!important` - stays inline */
		margin: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb cccccccccccccc !important;
		/* 101 chars - the last word wraps */
		margin: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			ccccccccccccccc !important;
		/* a comment as the last item: 100 chars stays inline */
		margin: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb cccccc /* c */ !important;
		/* 101 chars - the comment wraps */
		margin: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb ccccccc
			/* c */ !important;
		/* a wide character in a comment behind `!important`: 100 chars stays inline */
		margin: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb cccc !important /* 漢é */;
		/* 101 chars - the last word wraps */
		margin: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			ccccc !important /* 漢é */;
		/* a broken comma list, its last line at 100 chars */
		will-change:
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccc !important;
		/* 101 chars - the last word wraps */
		will-change:
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
			ccccccccccccccccccc !important;
		/* an item of several words, its last word at 100 chars */
		transition:
			a 1s,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb cccccccccccccccccccc !important;
		/* 101 chars - the last word wraps */
		transition:
			a 1s,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				ccccccccccccccccccccc !important;
		/* the same in a custom property's list: 100 chars stays on its line */
		--aaa:
			a 1s,
			bbbbbbbbbbbbbbbb bbbbbbbbbbbbbbbbbbbbbbbbbb cccccccccccccccccccccccccccccccccccccc !important;
		/* 101 chars - the last word wraps */
		--aaa:
			a 1s,
			bbbbbbbbbbbbbbbb bbbbbbbbbbbbbbbbbbbbbbbbbb
				ccccccccccccccccccccccccccccccccccccccc !important;
		/* and with a comment inside the item: 100 chars stays on its line */
		--aaa:
			a 1s,
			bbbbbbbbbbbbbbbb /* c */ bbbbbbbbbbbbbbbbbbbbbbbbbb cccccccccccccccccccccccccccccc !important;
		/* 101 chars - the last word wraps */
		--aaa:
			a 1s,
			bbbbbbbbbbbbbbbb /* c */ bbbbbbbbbbbbbbbbbbbbbbbbbb
				ccccccccccccccccccccccccccccccc !important;
		/* a grid value: 100 chars stays inline */
		grid-template-columns: [a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1fr !important;
		/* 101 chars - the value drops beneath the colon */
		grid-template-columns:
			[a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1fr !important;
		/* nothing breaks ahead of `!important`: a lone word overruns */
		will-change: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa !important;
		/* so does a last word already alone on its line */
		margin: aaaaaaaaaaaaaaaaaaaaaaa
			ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc !important;
	}
</style>
