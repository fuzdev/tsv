<style>
	div {
		/* the comment and the argument's first word fill the line to exactly 100 columns */
		background:
			a 1s,
			fn(
				b,
				/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaa
					2px,
				d
			);
		/* 101 columns: the word drops below the comment, at the comment's own level */
		background:
			a 1s,
			fn(
				b,
				/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
				aaaaaaaaaaaaaaaa 2px,
				d
			);
		/* the rest of the dropped argument wraps one level below it */
		background:
			a 1s,
			fn(
				b,
				/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
				aaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
					dddddddddddddddddddddddddddddd 2px,
				d
			);
		/* a function that is the whole value */
		background: fn(
			b,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaaaa
				2px,
			d
		);
		background: fn(
			b,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaaaaa 2px,
			d
		);
		background: fn(
			b,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				dddddddddddddddddddddddddddddd 2px,
			d
		);
	}
</style>
