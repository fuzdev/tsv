<style>
	/* a comment ends a hex escape by itself, and the one space ahead of it is the escape's
	terminator */
	@import 'a' supports(a: \31 /* c */ 0.5);
	@supports (a: \31 /* c */ 0.5) and (b: \31 /* c */ c) {
		b {
			color: red;
		}
	}
	@supports (\31 /* c */: b) and (a: x\31 /* c */, b) and (c: \31 /* c */) {
		b {
			color: red;
		}
	}
</style>
