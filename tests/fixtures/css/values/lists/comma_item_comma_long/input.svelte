<style>
	div {
		/* first function item at 100 chars with its comma - stays inline */
		background-image:
			linear-gradient(135deg, rgba(0, 0, 0, 0) 0%, rgba(255, 255, 255, 1) 10000000000000000000000%),
			linear-gradient(0deg, red 0%, blue 100%);
		/* first function item at 101 chars with its comma - the item breaks */
		background-image:
			linear-gradient(
				135deg,
				rgba(0, 0, 0, 0) 0%,
				rgba(255, 255, 255, 1) 100000000000000000000000%
			),
			linear-gradient(0deg, red 0%, blue 100%);
		/* a middle function item at 101 chars with its comma - the item breaks */
		background-image:
			linear-gradient(0deg, red 0%, blue 100%),
			linear-gradient(
				135deg,
				rgba(0, 0, 0, 0) 0%,
				rgba(255, 255, 255, 1) 100000000000000000000000%
			),
			linear-gradient(0deg, red 0%, blue 100%);
		/* a custom property's comma list - the same 101-char item breaks */
		--a:
			linear-gradient(
				135deg,
				rgba(0, 0, 0, 0) 0%,
				rgba(255, 255, 255, 1) 100000000000000000000000%
			),
			linear-gradient(0deg, red 0%, blue 100%);
		/* the last item at 100 chars with its semicolon - stays inline */
		background-image:
			linear-gradient(0deg, red 0%, blue 100%),
			linear-gradient(135deg, rgba(0, 0, 0, 0) 0%, rgba(255, 255, 255, 1) 10000000000000000000000%);
		/* a word item whose comma reaches 100 chars stays on the line */
		transition-property:
			aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, bbbbbbbbb,
			cccc, dddd;
		/* one char more - its comma would reach 101, so the word wraps */
		transition-property:
			aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa,
			bbbbbbbbbb, cccc, dddd;
		/* the comment-bearing list takes the same boundary */
		transition-property: /* c */
			aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, bbbbbbbbb,
			cccc, dddd;
		transition-property: /* c */
			aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa, aaaaaaaaaa,
			bbbbbbbbbb, cccc, dddd;
	}
</style>
