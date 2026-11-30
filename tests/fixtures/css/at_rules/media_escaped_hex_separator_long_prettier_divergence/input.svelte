<style>
	/* 100 chars: the first query's line */
	@import 'a' layer(x) supports(a: b) aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  bb\32  and (c: d),
		e;
	/* 101 chars: the query breaks, both spaces of each escape counted */
	@import 'a' layer(x) supports(a: b) aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  bb\32  and
			(c: d),
		e;
	/* the escape ends in the last column: the space it would own is the line break */
	@import 'a' aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31
			and (b: c),
		d;
	/* 100 chars: both spaces, inline */
	@media aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  and (b: cccccccccccccccccccccccccccccccccccccc) {
		d {
			color: red;
		}
	}
	/* 101 chars: the query breaks behind the `and`, the terminator ahead of it stays */
	@media aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  and
		(b: cccccccccccccccccccccccccccccccccccccc) {
		d {
			color: red;
		}
	}
</style>
