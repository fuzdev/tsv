<style>
	@media print {
		div {
			/* the comment and the member's first word at 100 columns: the word stays, the rest wraps */
			background:
				a 1s,
				/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */ aaaaaaaaaaaaaaa
					2px,
				b;
			/* 101 columns: the word drops below the comment, at the comment's own level */
			background:
				a 1s,
				/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
					aaaaaaaaaaaaaaaa 2px,
				b;
			/* a function that breaks below the comment */
			background:
				a 1s,
				/* c */
					linear-gradient(
						bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb 10%,
						dddddddddddddddddddddddddddddddddddddddddddddddddd 20%
					)
					2px,
				b;
			/* a function's argument */
			background: fn(
				b,
				/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
					bbbbbbbbbbbbbbbbbbbb 2px,
				d
			);
			/* a custom property's list */
			--prop:
				a 1s,
				/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
					bbbbbbbbbbbbbbbbbbbb 2px,
				b;
		}
	}

	/* a descriptor's list, whose at-rule is the block itself */
	@font-face {
		src:
			local('a'),
			/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
				url('bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb') format('woff2'),
			url('b') format('woff');
	}

	div {
		/* the at-rule nested in the rule */
		@supports (a: b) {
			background:
				a 1s,
				/* cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc */
					bbbbbbbbbbbbbbbbbbbb 2px,
				b;
		}
	}
</style>
