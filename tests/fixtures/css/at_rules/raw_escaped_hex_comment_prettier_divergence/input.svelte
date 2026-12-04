<style>
	/* a comment ends a hex escape by itself, and the one space ahead of it is the escape's
	terminator */
	@custom-media --a\31 /* c */ (b: c);
	@media \31 /* c */ a {
		b {
			color: red;
		}
	}
	@media a\31 /* c */ {
		b {
			color: red;
		}
	}
	@container (a: \31 /* c */ b) {
		b {
			color: red;
		}
	}
	@container a\31 /* c */ (b: c) {
		b {
			color: red;
		}
	}
	@container a\31 /* c */ not (b: c) {
		b {
			color: red;
		}
	}
	/* control: a separator behind the terminator is one of its own */
	@container a\31  (b: c) {
		b {
			color: red;
		}
	}
</style>
