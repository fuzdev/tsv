<style>
	a {
		/* a `-` behind a unit is the unit's own next character, so a number behind it abuts the
		unit and keeps its bytes: a leading zero would join it */
		a: 1px-0.5;
		a: 1px-0.5px;
		a: 1.5px-0.5px;
		b: 1a-0.5;
		b: 1a2-0.5;
		b: 1é-0.5;
		b: 1---0.5;
		b: 1px---0.5;
		b: 1px-0.5-.50;
		/* so does an all-zero fraction, whose `.` is dropped with it */
		b: 1px-1;
		b: 1px-0px;
		b: 1\31 -1;
		b: calc(1px-1px);
		/* an escape ends a unit too */
		c: 1\31 -0.5px;
		c:
			1\,
			-0.5px;
		/* an exponent behind the `-` is the unit's, so dropping a zero one would rename it */
		d: 1px-5;
		d: 1px-1e1;
		d: 1px-1e1;
		/* a unit that is one `e` would take a signed digit as an exponent */
		e: 1e+0.5;
		e: 1e+0.5px;
		e: 1e-0.5;
		e: 5e+0.5;
		f: 5e+1px;
		f: 5e-1px;
		f: 5e-0.5;
		f: 1E+0.5;
		/* the unit of a run of abutting numbers is the one behind its last */
		f: 1.0e+0.5;
		f: 1.5e+0.5px;
		f: 1.0e+1.0;
		f: 0.5.5e-.50;
		f: 1.0px-0.5;
		f: 5e1.0e+0.5;
		/* and the unit of a number behind a joined sign is its own */
		f: 1px-0.5e5e0;
		f: 1px-0.5e+0.5;
		f: 1px-0.5.0e+0.5;
		f: 1e+0.5e+0.5;
		f: 1e+0.5e-.50e+0.5;
		/* inside a function and beside other values */
		g: f(1px-0.5px, 2.5px);
		g: calc(1px-0.5px);
		g: calc(1px-1e5e0);
		h: b 1px-0.5px c;
		h: b 1e+0.5 c;
		/* a custom property */
		--a: 1px-0.5;
		--b: 1e+0.5;
		--c: 5e+1px;
		--c: 1.0e+0.5;
		/* beside a comment */
		i: /* c */ 1e+0.5;
		i: /* c */ 1e+0.5px;
		i: /* c */ 5e+0.5px;
		i: /* c */ 1px-0.5;
		i: f(/* c */ 1e+0.5);
		i: /* c */ 1E+0.5;
		i: /* c */ 1.0e+0.5;
		i: /* c */ 1e3.0e+0.5;
		/* a unicode range a number abuts */
		j: U+1 0.0;
		j: U+1 0.5;
		j: U+26-1 0.5;
		j: U+1- 0.5;
		j: U+4?? 0.5;
		j: U+1 0+0.5;
		--d: U+1 0.0;
		--d: U+1 0/2;
		/* a `+` glued behind a hex escape signs its number */
		k: \a+ 0.5px;
		k: \e9+ 0.5;
		k: \31 +0.5px;
		/* where nothing would move, the number normalizes */
		l: 1px-1.5px;
		l: 1px-1.05;
		l: 1px-10;
		l: 1-0.5;
		l: 1%-0.5;
		l: 1px+0.5px;
		l: 1px -0.5px;
		l: 1em-1.5;
		l: 1ee-1;
		l: 1e3e+0.5;
		l: 1.0-1;
		l: 1.1.0-0.5;
		l: /* c */ 1e3e+0.5;
		l: U+26, 0.5;
	}
</style>
