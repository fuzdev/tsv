<style>
	a {
		/* U+000B (vertical tab) is not CSS whitespace: at the start or the end of a value it is the
		value's own text */
		color: b;
		border-color: b;
		outline-color:  b;
		caret-color: b ;
		width: 1.50px;
		height: 1.5px;
		fill: #FFF;
		src: f(b);
		font-family: b, c;
		grid-area: b c;
		row-gap: /* c */ b ;
		/* beside `!important`, which a vertical tab keeps from being the value's last two tokens */
		top: b !important;
		left: b !important;
		right: b !important;
		/* a custom property may hold nothing else */
		--a: ;
		--b: c;
		--d:  !important;
	}
	b {
		transition:
			c 1s,
			d 2s;
	}
	c {
		/* nor is a C1 control: U+0085 (next line) */
		color: b;
		border-color: b;
		outline-color:  b;
		caret-color: b ;
		inset: ;
		width: 1.50px;
		height: 1.5px;
		fill: #FFF;
		src: f(b);
		font-family: b, c;
		grid-area: b c;
		gap: /* c */ ;
		row-gap: /* c */ b ;
		top: b !important;
		left: b !important;
		right: b !important;
		--a: ;
		--b: c;
		--d:  !important;
		/* the first and the last of them, U+0080 and U+009F */
		color: b;
		border-color: b;
		inset: ;
		width: 1.5px;
		--a: ;
	}
	d {
		transition:
			c 1s,
			d 2s;
	}
</style>
