<style>
	/* 100 chars: both spaces, inline */
	.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb {
		color: red;
	}
	/* 101 chars: the line break is the terminator, the indent the combinator */
	.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31
		.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb {
		color: red;
	}
	/* 100 chars in an argument list */
	:is(.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {
		color: red;
	}
	/* 101 chars: the argument list opens, the selector inside it fits */
	:is(
		.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\31  .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
	) {
		color: red;
	}
</style>
