<style>
	div {
		/* the argument's first two words at 100 columns: they stay together, the rest wraps one level in */
		background: fn(
			b /* c */,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				2px,
			d
		);
		/* 101 columns: the second word wraps, one level in too */
		background: fn(
			b /* c */,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb 2px,
			d
		);
		/* three lines */
		background: fn(
			b /* c */,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				ddddddddddddddddddddddddddddddddddddddddddddd 2px,
			d
		);
		/* the comment inside the argument */
		background: fn(
			b,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
				/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */ 2px,
			d
		);
		/* the last argument */
		background: fn(
			b /* c */,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb 2px
		);
		/* a single argument */
		background: fn(
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb /* c */ 2px
		);
		/* a function in the argument */
		background: fn(
			b /* c */,
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
				gn(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) 2px,
			d
		);
		/* an argument inside a function that fits */
		background: fn(b /* c */, aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 2px, d);
	}
</style>
