<style>
	/* a unit that is one `e` would take a signed digit as an exponent, so the number behind it
	keeps its bytes */
	@import 'a' supports(a: 1e+.50px);
	@custom-media --a (a: 1e+.50px);
	@media (a: 1e+.50) and (b: 1e+.50px) {
		e {
			color: red;
		}
	}
	@supports (a: 1e+.50) and (b: 1e+.50px) and (c: 5e0e+.50) and (d: f(1e+.50)) {
		e {
			color: red;
		}
	}
	@supports (a: 1E+.50) and (b: 1.0.0e+.5) and (c: 1e3.0e+.50) {
		e {
			color: red;
		}
	}
	@media (a: 1.0.0e+.5) {
		e {
			color: red;
		}
	}
	/* where nothing would move, the number normalizes */
	@media (a: 1em+.50) and (b: 1-.50) and (c: 5e0e+.50) and (d: 5e0e+1.0) {
		e {
			color: red;
		}
	}
	@supports (a: 1em+.50) and (c: 1e + .50) and (d: 1e3e+.50) {
		e {
			color: red;
		}
	}
</style>
