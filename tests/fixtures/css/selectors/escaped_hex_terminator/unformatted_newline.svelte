<style>
	/* a hex escape's terminator prints as one space, a tab or a newline too */
	.a\31
b {
		color: red;
	}
	#a\31
b {
		color: red;
	}
	.a\31
.b {
		color: red;
	}
	:is(.a\31
b) {
		color: red;
	}
	:foo\31
b(c) {
		color: red;
	}
	:A\31
b {
		color: red;
	}
	::part(a\31
b) {
		color: red;
	}
	::part(a\31
b c) {
		color: red;
	}
</style>
