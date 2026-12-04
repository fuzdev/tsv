<style>
	/* a C1 control (U+0085 here) is no identifier character and no whitespace: an attribute's value may
	hold one, and a selector's name only an escaped one */
	[a=''] {
		color: red;
	}
	[a='b'] {
		color: red;
	}
	.a\,
	#\b,
	[a\='b'],
	:a\,
	::part(a\) {
		color: red;
	}
	/* the first and the last of them, U+0080 and U+009F */
	[a=''] {
		color: red;
	}
	.a\ {
		color: red;
	}
</style>
