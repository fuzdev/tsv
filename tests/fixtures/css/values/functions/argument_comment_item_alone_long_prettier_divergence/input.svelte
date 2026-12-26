<style>
	div {
		/* the last function of the value, alone on its line: 100 columns with the `;` */
		background: 2px
			fn(/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		/* 101 columns: it opens */
		background: 2px
			fn(
				/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			);
		/* with `!important`: 100 columns */
		background: 2px
			fn(/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbb) !important;
		/* 101 columns */
		background: 2px
			fn(
				/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			) !important;
		/* the last function of a comma list: 100 columns */
		will-change:
			a,
			fn(/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		/* 101 columns */
		will-change:
			a,
			fn(
				/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			);
		/* a custom property: 100 columns */
		--prop: 1px
			fn(/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		/* 101 columns */
		--prop: 1px
			fn(
				/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			);
	}
</style>
