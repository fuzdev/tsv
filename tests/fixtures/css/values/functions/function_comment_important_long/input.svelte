<style>
	div {
		/* !important counts toward width; exactly 100 cols, stays inline. */
		prop: fn(/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa) !important;
		/* One col longer (101): the function wraps, ') !important' trails the paren. */
		prop: fn(
			/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		) !important;
		/* A comment behind it counts by its columns, not its bytes: exactly 100 cols. */
		prop: fn(/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa) !important /* 漢é */;
		/* One col longer (101): the function wraps. */
		prop: fn(
			/* c */ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		) !important /* 漢é */;
	}
</style>
