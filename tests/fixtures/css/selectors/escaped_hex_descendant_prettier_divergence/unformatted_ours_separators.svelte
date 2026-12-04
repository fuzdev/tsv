<style>
	/* a hex escape owns one whitespace, its terminator; the descendant combinator is the next */
	.a\31	 b {
		color: red;
	}
	#a\31	 b {
		color: red;
	}
	a\31	 b {
		color: red;
	}
	.a\31   .b {
		color: red;
	}
	.a\31 	#b {
		color: red;
	}
	.a\31		* {
		color: red;
	}
	.a\31
	[b] {
		color: red;
	}
	.a\31 
	:hover {
		color: red;
	}
	.a\31  ::before {
		color: red;
	}
	.a\31  b\32  c {
		color: red;
	}
	.a\31  ns|b {
		color: red;
	}
	.a\31  --b {
		color: red;
	}
	.a\31  \62 {
		color: red;
	}
	.a\31  :is(b) {
		color: red;
	}
	.a\31  .b,
	.c\32  .d {
		color: red;
	}
	/* six digits take a terminator too */
	.a\000031  b {
		color: red;
	}
	/* a pseudo name ending in an escape */
	:a\31	 b {
		color: red;
	}
	::a\31	 b {
		color: red;
	}
	/* inside an argument list */
	:is(.a\31  b, c) {
		color: red;
	}
	:not(.a\31  .b, .c\32  .d) {
		color: red;
	}
	:has(> .a\31  .b) {
		color: red;
	}
	:foo(a\31  b) {
		color: red;
	}
	:host(.a\31  b) {
		color: red;
	}
	::slotted(.a\31  b) {
		color: red;
	}
	:lang(a\31  b) {
		color: red;
	}
	/* nested */
	p {
		.a\31	 b {
			color: red;
		}
		.a\31  & {
			color: red;
		}
	}
	/* one space is the terminator alone: one compound */
	.a\31 b {
		color: red;
	}
	.a\31 .b {
		color: red;
	}
	/* a token that needs no space before it ends the escape by itself */
	.a\31  >  b {
		color: red;
	}
	.a\31  ,
	b {
		color: red;
	}
	:is(.a\31  , b\32  ) {
		color: red;
	}
	/* a seventh digit is the name's own, so the space behind it is the combinator */
	.a\00000031 b {
		color: red;
	}
	/* an identity escape has no terminator */
	.a\,  b {
		color: red;
	}
</style>
