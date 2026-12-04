<style>
	/* a number the next one abuts keeps its bytes: normalizing it re-reads the pair */
	@import 'a' (b: 1.0.0px);
	@import 'a' supports(b: 1.0.0px);
	@custom-media --a (b: 1.0.0px);
	@media (a: 1.0.0px) and (b: 0.0.5px) and (c: 1.0e3.0px) and (d: 1.50px) {
		e {
			color: red;
		}
	}
	@media (a: 5e0.5) and (c: 1..5) and (d: -1.0.0) {
		e {
			color: red;
		}
	}
	@media (a: 1.0.0dppx), (b: 1.5.50) {
		e {
			color: red;
		}
	}
	@supports (a: 1.0.0px) and (b: 0.0.5px) and (c: f(1.0.0)) and (d: 1.50px) {
		e {
			color: red;
		}
	}
	@supports (a: 5e0.5) and (b: 5e0e1) and (c: 1..5) and (d: -1.0.0) {
		e {
			color: red;
		}
	}
	/* two hyphens are ident content, so a number behind them abuts the ident or unit they are
	in, and the number ahead of it normalizes */
	@import 'a' supports(b: 1px--.50);
	@custom-media --b (b: 1px--.50);
	@media (a: --.50) and (b: --1.0) and (c: 1--.50) and (d: 1px--.50) and (e: 1.0px--1.50) {
		e {
			color: red;
		}
	}
	@supports (a: --.50) and (b: --1.0) and (c: 1--.50) and (d: 1px--.50) and (e: 1.0px--1.50) {
		e {
			color: red;
		}
	}
	/* a number a unit abuts is the unit's tail */
	@media (a: 1px.5) and (b: 1a.50) {
		e {
			color: red;
		}
	}
	@supports (a: 1px.5) and (b: 1a.50) {
		e {
			color: red;
		}
	}
</style>
