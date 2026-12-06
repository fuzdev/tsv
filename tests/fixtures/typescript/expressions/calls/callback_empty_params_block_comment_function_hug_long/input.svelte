<script lang="ts">
	// A block comment alone in a function expression's empty parameter list hugs as the
	// arrow's does: the hug is measured to the list's opening paren
	foo('dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', function (
		/* c */
	) {
		a();
	});

	// one column more breaks every argument out
	foo(
		'ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd',
		function (/* c */) {
			a();
		}
	);

	// a test call, `new`, a member chain, a generator and a named function hug alike
	it('dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', function (
		/* c */
	) {
		a();
	});
	new Foo('dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', function (
		/* c */
	) {
		a();
	});
	x.foo('dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', function (
		/* c */
	) {
		a();
	});
	foo('dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', function* (
		/* c */
	) {
		a();
	});
	foo('dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', function f(
		/* c */
	) {
		a();
	});

	// a line comment breaks the list open as well
	foo('dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', function (
		// c
	) {
		a();
	});
</script>
