<style>
	/* an escape is ident content and its terminator belongs to it, so a number behind either
	abuts the ident and keeps its bytes: a leading zero would join the ident */
	@import 'a' supports(b: \31 .50px);
	@import 'a' (b: \31 .50px);
	@custom-media --a (b: \31 .50px);
	@media (a: \31 .50px) and (b: x\41 .50) and (c: -\31 .50px) and (d: \000031 .50px) {
		e {
			color: red;
		}
	}
	@supports (a: \31 .50px) and (b: x\41 .50) and (c: -\31 .50px) and (d: \000031 .50px) {
		e {
			color: red;
		}
	}
	@supports (a: f(\31 .50px)) and (b: \31 .50%) and (c: /* c */ \31 .50px) {
		e {
			color: red;
		}
	}
	/* no terminator */
	@media (a: \31.50px) and (b: \000031.50px) and (c: x\41.50) {
		e {
			color: red;
		}
	}
	@supports (a: \31.50px) and (b: \000031.50px) and (c: x\41.50) {
		e {
			color: red;
		}
	}
	/* a digit or a sign is the ident's own next character */
	@media (a: \31 2.50px) and (b: \31 1.0) and (c: \31 -.50px) and (d: \31 -1.0) {
		e {
			color: red;
		}
	}
	@media (a: \31 2-.50px) and (b: \31 --.50px) {
		e {
			color: red;
		}
	}
	/* a digit run continues an ident behind two hyphens, and is a number behind a `.` or a number */
	@media (a: --2-.50px) and (b: .-1-0.5) and (c: 1.0.0-1-0.5) {
		e {
			color: red;
		}
	}
	/* an escape or a digit in a unit, and a number behind one that has left the ident */
	@media (a: 1\31 .50px) and (b: \31 2.50-0.5px) and (c: 1px2-.50) {
		e {
			color: red;
		}
	}
	@supports (a: \31 2.50px) and (b: \31 1.0) and (c: \31 -.50px) and (d: \31 -1.0) {
		e {
			color: red;
		}
	}
	@supports (a: \31 2-.50px) and (b: \31 --.50px) {
		e {
			color: red;
		}
	}
	/* an escape that is no hex escape has no terminator, and a number abuts it too */
	@media (a: \,.50px) {
		e {
			color: red;
		}
	}
	@supports (a: \,.50px) {
		e {
			color: red;
		}
	}
	/* a space behind the terminator, or behind a name that needs none, separates: the number
	is a value of its own */
	@media (a: \31  0.5px) and (b: \31 c 0.5px) and (c: \\31 0.5px) and (d: \, 0.5px) {
		e {
			color: red;
		}
	}
	@supports (a: \31  0.5px) and (b: \31 c 0.5px) and (c: \\31 0.5px) and (d: \, 0.5px) {
		e {
			color: red;
		}
	}
	/* a `+` is no ident content, so its number is a value of its own */
	@media (a: \31 +0.5px) {
		e {
			color: red;
		}
	}
	@supports (a: \31 +0.5px) {
		e {
			color: red;
		}
	}
</style>
