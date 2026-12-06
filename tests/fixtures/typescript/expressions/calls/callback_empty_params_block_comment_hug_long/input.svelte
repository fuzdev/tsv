<script lang="ts">
	// A block comment alone in an empty parameter list is the one signature the last-argument
	// hug prints breakable, so the hug is measured to the list's opening paren: it holds while
	// `fn(a, (` fits, the list breaking open around the comment
	foo('ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', (
		/* c */
	) => {
		a();
	});

	// one column more breaks every argument out
	foo(
		'dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd',
		(/* c */) => {
			a();
		}
	);

	// a test call takes the same layout — the comment is the arrow's, so it is no test call
	it('dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', (
		/* c */
	) => {
		a();
	});
	it(
		'ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd',
		(/* c */) => {
			a();
		}
	);

	// `new` and a member chain
	new Foo('ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', (
		/* c */
	) => {
		a();
	});
	x.foo('ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', (
		/* c */
	) => {
		a();
	});
</script>
