<style>
	a {
		/* a number the next one abuts keeps its bytes: normalizing it re-reads the pair */
		a: 0.0.5px;
		b: 1.0.0;
		c: 1.0.0px;
		d: -1.0.0;
		d: +1.0.0;
		e: 1.0.0%;
		f: 1.50.50px;
		g: 1.0.0/2;
		h: 1.0.0 1;
		i: 1.0.0 !important;
		/* a zero exponent the next number, or a second exponent, abuts */
		j: 5e0.5;
		k: 5e0e1;
		k: 5e+0.5;
		k: 5e-0.5;
		k: 5E0E1;
		/* a trailing dot behind a fraction */
		l: 5.0.;
		/* inside a function */
		m: f(1.0.0, 2.50);
		n: calc(1.0.0 + 2px);
		o: rgb(1.0.0 2 3);
		o: rgb(1 2 3 / 1.0.0);
		p: rgba(1, 2, 3, 0.0.5);
		p: var(--a, 1.0.0);
		/* beside a comment */
		q: /* c */ 1.0.0;
		q: /* c */ 5e0e1;
		r: f(/* c */ 1.0.0);
		r: f(/* c */ 1..5);
		/* two hyphens are ident content, so a number behind them abuts the ident or unit they
		are in, and the number ahead of it normalizes */
		r: --.50;
		r: /* c */ --.50;
		r: /* c */ --1.0;
		r: /* c */ 1--.50;
		r: /* c */ 1px--.50;
		r: /* c */ 1.0px--1.0;
		r: f(/* c */ 1px--.50);
		/* version-like custom properties */
		--a: 1.0.0;
		--b: 1.10.0;
		--c: 1.0.0-beta.10;
		--d: 10.0.0.10;
		/* a token between them ends the number: each normalizes alone */
		s: 1.0 .50;
		t: 1.0px.50;
		u: 1.0-1.0;
		v: 1.0/.50;
	}
</style>
