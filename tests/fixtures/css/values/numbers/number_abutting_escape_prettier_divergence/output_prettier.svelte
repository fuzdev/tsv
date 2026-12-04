<style>
	a {
		/* an escape is ident content and its terminator belongs to it, so a number behind either
		abuts the ident and keeps its bytes: a leading zero would join the ident */
		a: \31 0.5px;
		a: \31 0.5;
		a: \31 0.5%;
		a: \31 0.5e3;
		b: x\41 0.5;
		b: -\31 0.5px;
		c: \000031 0.5px;
		/* no terminator */
		d: \31.50px;
		d: \000031.50px;
		d: x\41.50;
		/* a digit or a sign is the ident's own next character */
		e: \31 2.5px;
		e: \31 1;
		e: \31 -0.5px;
		e: \31 -1;
		/* beside other values and inside a function */
		f: b \31 0.5px c;
		g: f(\31 0.5px, 2.5px);
		g: f(x\41 0.5);
		/* a custom property */
		--a: \31 0.5px;
		/* beside a comment */
		h: \31 0.5px /* c */ 2px;
		h: /* c */ \31 0.5px;
		h: /* c */ \31 0.5;
		h: /* c */ \31 0.5%;
		h: /* c */ \31 0.5e3;
		h: /* c */ x\41 0.5;
		h: /* c */ -\31 0.5px;
		h: /* c */ \000031 0.5px;
		i: /* c */ \31.50px;
		i: /* c */ \000031.50px;
		i: /* c */ x\41.50;
		j: /* c */ \31 2.5px;
		j: /* c */ \31 1;
		j: /* c */ \31 -0.5px;
		j: /* c */ \31 -1;
		j: /* c */ \31 2-0.5px;
		j: /* c */ \31 --.50px;
		j: /* c */ \31 2px;
		j: /* c */ #\31 0.5px;
		k: f(/* c */ \31 0.5px);
		k: f(/* c */ \31.50px);
		k: f(/* c */ x\41 0.5);
		--b: /* c */ \31 0.5px;
		/* an escape that is no hex escape has no terminator, and a number abuts it too */
		l: \, 0.5px;
		l: /* c */ \, 0.5px;
		/* a space behind the terminator, or behind a name that needs none, separates: the number
		is a value of its own */
		m: \31 0.5px;
		m: /* c */ \31 0.5px;
		n: /* c */ \31 b 0.5px;
		n: /* c */ \\31 0.5px;
		n: /* c */ \, 0.5px;
		/* a `+` is no ident content, so its number is a value of its own */
		o: /* c */ \31 +0.5px;
	}
</style>
