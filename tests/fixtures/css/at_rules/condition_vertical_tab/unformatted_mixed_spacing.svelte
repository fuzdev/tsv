<style>
	/* U+000B (vertical tab) is not CSS whitespace: in a condition it is the text of what holds it */
	@import 'a' supports(a: bc);
	@import 'a' supports(a: b);
	@supports (a: bc) and (  d:e  ) and (f: g ) {
		b {
			color: red;
		}
	}
	@supports (a : b) and ( c: d) {
		b {
			color: red;
		}
	}
	@supports (a: b      c) and (d: 1px2px) {
		b {
			color: red;
		}
	}
	@supports (a: f(bc)) and (d: f(e, g)) {
		b {
			color: red;
		}
	}
	@supports font-tech(a) and (not(b: c)) {
		b {
			color: red;
		}
	}
	@supports ((a: bc) and (d: e)) {
		b {
			color: red;
		}
	}
	@container (a: bc) and (d) {
		b {
			color: red;
		}
	}
	@container style(--a: b) {
		b {
			color: red;
		}
	}
</style>
