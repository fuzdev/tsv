<style>
	/* a unit that is one `e` would take a signed digit as an exponent, so the number behind it
	keeps its bytes */
	@import 'a' supports(a: 1e+0.5px);
	@custom-media --a (a: 1e+0.5px);
	@media (a: 1e+0.5) and (b: 1e+0.5px) {
		e {
			color: red;
		}
	}
	@supports (a: 1e+0.5) and (b: 1e+0.5px) and (c: 5e+0.5) and (d: f(1e+0.5)) {
		e {
			color: red;
		}
	}
	@supports (a: 1E+0.5) and (b: 1.0e+0.5) and (c: 1e3.0e+0.5) {
		e {
			color: red;
		}
	}
	@media (a: 1.0e+0.5) {
		e {
			color: red;
		}
	}
	/* where nothing would move, the number normalizes */
	@media (a: 1em+0.5) and (b: 1-0.5) and (c: 5e0e+0.5) and (d: 5e0e+1) {
		e {
			color: red;
		}
	}
	@supports (a: 1em+0.5) and (c: 1e + 0.5) and (d: 1e3e+0.5) {
		e {
			color: red;
		}
	}
</style>
