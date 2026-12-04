<style>
	/* a C1 control (U+0085 here) is not whitespace: anywhere in a prelude it is the prelude's own
	text */
	@import 'a' layer(b);
	@import 'a' supports(a: bc);
	@layer a;
	@layer a, b;
	@namespace a 'b';
	@custom-media --a(b);
	@custom-media --a (b);
	@custom-selector :--a b;
	@media a {
		b {
			color: red;
		}
	}
	@media (a) {
		b {
			color: red;
		}
	}
	@media (a: b) and (c: d) {
		b {
			color: red;
		}
	}
	@media (a: 1.5) and (b: .50) {
		b {
			color: red;
		}
	}
	@media (a > 1px) and (1px<b) {
		b {
			color: red;
		}
	}
	@media a, b {
		b {
			color: red;
		}
	}
	@supports (a: b) {
		b {
			color: red;
		}
	}
	@supports (a: bc) and (d: e) and (f: g) {
		b {
			color: red;
		}
	}
	@supports (a: f(b, c)) and (d: e) {
		b {
			color: red;
		}
	}
	@supports selector(ab) {
		b {
			color: red;
		}
	}
	@supports not(a: b) {
		b {
			color: red;
		}
	}
	@container (a) {
		b {
			color: red;
		}
	}
	@container a (b) {
		b {
			color: red;
		}
	}
	@container a(b) {
		b {
			color: red;
		}
	}
	@scope (a) {
		b {
			color: red;
		}
	}
	@keyframes a {
		from {
			color: red;
		}
	}
	@page :first {
		margin: 1px;
	}
	@property --a {
		syntax: '*';
	}
	@font-face  {
		font-family: a;
	}
	@counter-style a {
		system: cyclic;
	}
	@unknown a;
	@unknown ;
	/* the first and the last of them, U+0080 and U+009F */
	@layer a;
	@supports (a: bc) and (d: e) {
		b {
			color: red;
		}
	}
	@media (a: b) {
		b {
			color: red;
		}
	}
</style>
