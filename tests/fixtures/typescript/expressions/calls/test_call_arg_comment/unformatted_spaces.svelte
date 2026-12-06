<script lang="ts">
	// a test call whose argument carries a comment is no test call (prettier's
	// `isTestCall`): its arguments lay out like any other call's, and a comment in the
	// leading or an inter-argument gap keeps its own line
	it(
		// c
		'text'  ,
		() => {
			a();
		}
	);

	it(
		'text'  ,
		// c
			() => {
			a();
		}
	);

	// the block spelling behaves the same
	describe(
		/* c */
		'text'  ,
		() => {
			a();
		}
	);

	// a directive alone on its line freezes the following argument here too
	test(
		// prettier-ignore
		'te  xt',
		() => {
			a();
		}
	);

	// a glued block comment is attached to its argument as well, so the call breaks its
	// arguments out
	it(
		'text',
		/* c */   () => {
			a();
		}
	);

	// a comment past the whole call is no argument's, so the test call stays flat
	it('text', () => {
		a();
	}); // c

	// a comment directly before an arrow callback's `=>` is the arrow's own, so the call breaks
	// its arguments out
	it(
		'does something long enough to overflow the print width when it is combined with',
		async () /* c */ => {
			a();
		}
	);

	// an expression body breaks below the `=>` as any call's last argument does, the call's `)`
	// glued to it: prettier drops that `)` to its own line only for an arrow carrying no comment
	it('does something long enough to overflow the print width when it is', () /* c */ =>
		a(bbbbbbbbbbbbbbbbbb)  );

	// a comment in an empty parameter list is the arrow's own too
	it(
		'does something long enough to overflow the print width when it is combined with the rest of it'  ,
		(/* c */) => {
			a();
		}
	);

	// a comment inside the parameter list is a parameter's, so the test call stays flat past the
	// width
	it('does something long enough to overflow the print width when it is combined', (done /* c */) => {
		a();
	});
</script>
