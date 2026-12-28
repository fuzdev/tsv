<style>
	div {
		/* the comment and the function at 100 columns: they share a line */
		background:
			a 1s,
			/* c */ fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb),
			b;
		/* 101 columns: the function drops below the comment, whole */
		background:
			a 1s,
			/* c */ fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb),
			b;
		/* 100 columns there: still whole */
		background:
			a 1s,
			/* c */
			fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb),
			b;
		/* 101 columns: it opens, its arguments one level in and its parenthesis under its name */
		background:
			a 1s,
			/* c */
			fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb),
			b;
		/* the last member, and with `!important` */
		background:
			a 1s,
			/* c */
			fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				);
		background:
			a 1s,
			/* c */
			fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				) !important;
		/* members of one word each */
		will-change:
			a,
			/* c */
			fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
		/* two comments, and one over two lines */
		background:
			a 1s,
			/* c */ /* d */
			fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
		background:
			a 1s,
			/* c
			d */
			fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
		/* a function in the function, at 100 columns: only the outer one opens */
		background:
			a 1s,
			/* c */
			fn(
					gn(
						aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
						bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
					),
					d
				),
			b;
		/* 101 columns: both open */
		background:
			a 1s,
			/* c */
			fn(
					gn(
						aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
						bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
					),
					d
				),
			b;
		/* a comment in the function too */
		background:
			a 1s,
			/* c */
			fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					/* d */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
		/* an operand joined to the function: the parenthesis stands under the member's start */
		background:
			a 1s,
			/* c */
			a/fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
		/* a word between the comment and the function: the function wraps, one level in */
		background:
			a 1s,
			/* c */ a
				fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
		/* a word or a comment after it: the member hangs, as it does with no leading comment */
		background:
			a 1s,
			/* c */
			fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				)
				2px,
			b;
		background:
			a 1s,
			/* c */
			fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				)
				/* d */,
			b;
		/* an operator glued ahead of the function: two values and more, which hang */
		background:
			a 1s,
			/* c */
			100%-fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
		--prop:
			a 1s,
			/* c */
			100%-fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
		/* a function in brackets, which prettier reads as several values */
		--prop:
			a 1s,
			/* c */
			[fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				)],
			b;
		/* a custom property: a function, a bare group */
		--prop:
			a 1s,
			/* c */
			fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
		--prop:
			a 1s,
			/* c */
			(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
	}

	@media print {
		div {
			background:
				a 1s,
				/* c */
					fn(
						aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
						bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
					),
				b;
			--prop:
				a 1s,
				/* c */
					fn(
						aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
						bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
					),
				b;
		}
	}

	/* a descriptor's list, whose at-rule is the block itself */
	@font-face {
		src:
			a 1s,
			/* c */
				fn(
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
					bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				),
			b;
	}
</style>
