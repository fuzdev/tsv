<style>
	a {
		/* an escape is ident content and its terminator belongs to it, so a number behind either
		abuts the ident and keeps its bytes: a leading zero would join the ident */
		a: \31 .50px;
		a: \31 .50;
		a: \31 .50%;
		a: \31 .50e3;
		b: x\41 .50;
		b: -\31 .50px;
		c: \000031 .50px;
		/* no terminator */
		d: \31.50px;
		d: \000031.50px;
		d: x\41.50;
		/* a digit or a sign is the ident's own next character */
		e: \31 2.50px;
		e: \31 1.0;
		e: \31 -.50px;
		e: \31 -1.0;
		/* beside other values and inside a function */
		f: b \31 .50px c;
		g: f(\31 .50px, 2.5px);
		g: f(x\41 .50);
		/* a custom property */
		--a: \31 .50px;
		/* beside a comment */
		h: \31 .50px /* c */ 2px;
		h: /* c */ \31 .50px;
		h: /* c */ \31 .50;
		h: /* c */ \31 .50%;
		h: /* c */ \31 .50e3;
		h: /* c */ x\41 .50;
		h: /* c */ -\31 .50px;
		h: /* c */ \000031 .50px;
		i: /* c */ \31.50px;
		i: /* c */ \000031.50px;
		i: /* c */ x\41.50;
		j: /* c */ \31 2.50px;
		j: /* c */ \31 1.0;
		j: /* c */ \31 -.50px;
		j: /* c */ \31 -1.0;
		j: /* c */ \31 2-.50px;
		j: /* c */ \31 --.50px;
		j: /* c */ \31 2PX;
		j: /* c */ #\31 .50px;
		k: f(/* c */ \31 .50px);
		k: f(/* c */ \31.50px);
		k: f(/* c */ x\41 .50);
		--b: /* c */ \31 .50px;
		/* an escape that is no hex escape has no terminator, and a number abuts it too */
		l: \,.50px;
		l: /* c */ \,.50px;
		/* a space behind the terminator, or behind a name that needs none, separates: the number
		is a value of its own */
		m: \31  .50px;
		m: /* c */ \31  .50px;
		n: /* c */ \31 b .50px;
		n: /* c */ \\31 .50px;
		n: /* c */ \, .50px;
		/* a `+` is no ident content, so its number is a value of its own */
		o: /* c */ \31 +.50px;
	}
</style>
