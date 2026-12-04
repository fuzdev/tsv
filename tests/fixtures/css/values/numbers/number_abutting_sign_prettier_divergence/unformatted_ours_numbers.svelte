<style>
	a {
		/* a `-` behind a unit is the unit's own next character, so a number behind it abuts the
		unit and keeps its bytes: a leading zero would join it */
		a: 1px-.50;
		a: 1px-.50px;
		a: 1.50px-.50px;
		b: 1a-.50;
		b: 1a2-.50;
		b: 1é-.50;
		b: 1---.50;
		b: 1px---.50;
		b: 1px-.50-.50;
		/* so does an all-zero fraction, whose `.` is dropped with it */
		b: 1px-1.0;
		b: 1px-0.0px;
		b: 1\31 -1.0;
		b: calc(1px-1.0px);
		/* an escape ends a unit too */
		c: 1\31 -.50px;
		c: 1\,-.50px;
		/* an exponent behind the `-` is the unit's, so dropping a zero one would rename it */
		d: 1px-5e0;
		d: 1px-1.0e1;
		d: 1px-1.e1;
		/* a unit that is one `e` would take a signed digit as an exponent */
		e: 1e+.50;
		e: 1e+.50px;
		e: 1e-.50;
		e: 5e0e+.50;
		f: 5e0e+1px;
		f: 5e0e-1px;
		f: 5e0e-.50;
		f: 1E+.50;
		/* the unit of a run of abutting numbers is the one behind its last */
		f: 1.0.0e+.5;
		f: 1.0.5e+.50px;
		f: 1.0.0e+1.0;
		f: .5.5e-.50;
		f: 1.0.0px-.50;
		f: 5e0e1.0e+.50;
		/* and the unit of a number behind a joined sign is its own */
		f: 1px-.5e+5e0;
		f: 1px-.50e+.50;
		f: 1px-.5.0e+.50;
		f: 1e+.50e+.50;
		f: 1e+.50e-.50e+.50;
		/* inside a function and beside other values */
		g: f(1px-.50px, 2.50px);
		g: calc(1px-.50px);
		g: calc(1px-1.0e+5e0);
		h: b 1px-.50px c;
		h: b 1e+.50 c;
		/* a custom property */
		--a: 1px-.50;
		--b: 1e+.50;
		--c: 5e0e+1px;
		--c: 1.0.0e+.5;
		/* beside a comment */
		i: /* c */ 1e+.50;
		i: /* c */ 1e+.50px;
		i: /* c */ 5e0e+.50px;
		i: /* c */ 1px-.50;
		i: f(/* c */ 1e+.50);
		i: /* c */ 1E+.50;
		i: /* c */ 1.0.0e+.5;
		i: /* c */ 1e3.0e+.50;
		/* a unicode range a number abuts */
		j: U+1.0.0;
		j: U+1.50;
		j: U+26-1.50;
		j: U+1-.50;
		j: U+4??.50;
		j: U+1.0+.50;
		--d: U+1.0.0;
		--d: U+1.0/2;
		/* a `+` glued behind a hex escape signs its number */
		k: \a +.50px;
		k: \e9+.50;
		k: \31+.50px;
		/* where nothing would move, the number normalizes */
		l: 1px-1.50px;
		l: 1px-1.050;
		l: 1px-10;
		l: 1-.50;
		l: 1%-.50;
		l: 1px+.50px;
		l: 1px -.50px;
		l: 1em-1.50;
		l: 1ee-1;
		l: 1e3e+.50;
		l: 1.0.0-1.0;
		l: 1.10.0-.5;
		l: /* c */ 1e3e+.50;
		l: U+26, .50;
	}
</style>
