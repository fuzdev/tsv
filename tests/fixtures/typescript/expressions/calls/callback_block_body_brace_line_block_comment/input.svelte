<script lang="ts">
	// A block comment on a callback body's `{` line, the first statement on the next line:
	// the comment moves to its own line above the statement.
	fn(() => {
		/* c */
		f(a);
	});

	// A function callback.
	fn(function () {
		/* c */
		f(a);
	});

	// The first argument.
	fn(() => {
		/* c */
		f(a);
	}, b);

	// A member chain.
	obj.fn1(1).fn2(() => {
		/* c */
		f(a);
	});

	// Two comments.
	fn(() => {
		/* c1 */ /* c2 */
		f(a);
	});

	// Glued to the statement, the comment stays on the statement's line.
	fn(() => {
		/* c */ f(a);
	});

	// Control: a function declaration.
	function g() {
		/* c */
		f(a);
	}
</script>

{fn(() => {
	/* c */
	f(a);
})}
