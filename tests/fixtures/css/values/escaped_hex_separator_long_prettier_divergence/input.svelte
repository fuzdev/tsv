<style>
	a {
		/* 100 chars: both spaces, inline */
		x: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;
		/* 101 chars: the line break is the terminator, the indent the separator */
		x: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;
		/* 100 chars in a function */
		x: f(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		/* 101 chars: the function opens, the argument inside it fits */
		x: f(
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		);
		/* the escape ends in the last column: the space it would own is the line break */
		x: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31
			b c;
		/* a list, its first value the long one */
		y:
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31
				b,
			c;
	}
</style>
