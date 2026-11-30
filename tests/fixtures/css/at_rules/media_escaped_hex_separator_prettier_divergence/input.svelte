<style>
	/* a hex escape owns one whitespace, its terminator; the separator is the next */
	@import 'a' b\31  and (c: d);
	@import 'a' b\31  and (c: d), e\32  and (f: g);
	@import 'a' supports(b: c\31  d);
	@import 'a' supports(selector(.a\31  .b));
	@custom-selector :--a .b\31  .c;
	@media a\31  and (b: c) {
		d {
			color: red;
		}
	}
	@media a\31  and (b: c), d\32  and (e: f) {
		g {
			color: red;
		}
	}
	@media not a\31  and (b: c) {
		d {
			color: red;
		}
	}
	@supports not selector(.a\31  .b) {
		c {
			color: red;
		}
	}
	@supports selector(.a\31  b) {
		c {
			color: red;
		}
	}
</style>
