<style>
	div {
		/* 100 chars with `!important` - stays inline */
		will-change: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbb, ccccccccccccccccccccccccccc !important;
		/* 101 chars - breaks after the colon */
		will-change:
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbb, cccccccccccccccccccccccccccc !important;
		/* a function item: 100 chars stays inline */
		transition: opacity(red), fn(aaa, bbb, cccccccccccccccccccccccccccccccccccccccccccc) !important;
		/* 101 chars - breaks after the colon, the function whole */
		transition:
			opacity(red), fn(aaa, bbb, ccccccccccccccccccccccccccccccccccccccccccccc) !important;
		/* a custom property: 100 chars stays inline */
		--aaaaaaaaaa: aaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccc !important;
		/* 101 chars - breaks after the colon */
		--aaaaaaaaaa:
			aaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, ccccccccccccccccccccccccccc !important;
		/* a leading comment: 100 chars stays inline */
		will-change: /* c */ aaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, ccccccccccccccccccc !important;
		/* 101 chars - breaks after the comment */
		will-change: /* c */
			aaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccc !important;
		/* a comment after the keyword counts too: 100 chars stays inline */
		will-change: aaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, ccccccccccccccccccc !important /* c */;
		/* 101 chars - breaks after the colon */
		will-change:
			aaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccc !important /* c */;
		/* one item per line, the last a function: 100 chars stays on its line */
		background:
			top left,
			fn(aaa, bbb, cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc) !important;
		/* 101 chars - the function breaks */
		background:
			top left,
			fn(
				aaa,
				bbb,
				ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			) !important;
	}
</style>
