<style>
	div {
		/* the comment and the member's first word at 100 columns: the word stays, the rest wraps */
		background:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaaaa
				2px,
			b;
		/* 101 columns: the word drops below the comment, at the comment's own level */
		background:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaaaaa 2px,
			b;
		/* the rest of the dropped member still wraps one level below it */
		background:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				dddddddddddddddddddddddddddddd 2px,
			b;
		/* a comment inside the member is an item like a word: what follows it wraps one level below */
		background:
			a 1s,
			aaa /* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
				bbbbbbbbbbbbbbbbbbbb 2px,
			b;
		/* each comment of a leading run */
		background:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			/* dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd */
			bbbbbbbbbbbbbbbbbbbb 2px,
			b;
		/* a run that packs two comments on its first line */
		background:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccc */
			/* dddddddddddddddddddddddddddddddddddddddd */
			bbbbbbbbbbbbbbbbbbbb 2px,
			b;
		/* a multi-line comment */
		background:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd */
			bbbbbbbbbbbbbbbbbbbb 2px,
			b;
		/* a function that fits below the comment */
		background:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			linear-gradient(red, blue) 2px,
			b;
		/* a function that breaks below the comment, however short the comment */
		background:
			a 1s,
			/* c */
			linear-gradient(
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb 10%,
					dddddddddddddddddddddddddddddddddddddddddddddddddd 20%
				)
				2px,
			b;
		/* the first member's comment stays on the colon's line, its member one level below */
		background: /* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			bbbbbbbbbbbbbbbbbbbb 2px,
			b;
		/* the last member, one word, with `!important` */
		font-family:
			a,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			bbbbbbbbbbbbbbbbbbbb !important;
		/* a comment over two lines, the word after it alone */
		will-change:
			a,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd */ bbbbbbbbbbbbbbbbbbbb;
		/* a custom property's list */
		--prop:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaaaa
				2px,
			b;
		--prop:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaaaaa 2px,
			b;
		--prop:
			a 1s,
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
			aaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				dddddddddddddddddddddddddddddd 2px,
			b;
	}
</style>
