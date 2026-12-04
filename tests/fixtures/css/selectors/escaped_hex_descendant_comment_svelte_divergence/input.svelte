<style>
	/* a hex escape's terminator and the descendant combinator beside a comment */
	.a\31  b /* c */ d {
		color: red;
	}
	.a /* c */ .b\31  d {
		color: red;
	}
	:is(.a\31  b /* c */) {
		color: red;
	}
	/* a comment after the combinator's whitespace ends the escape by itself */
	.a\31 /* c */ b {
		color: red;
	}
</style>
