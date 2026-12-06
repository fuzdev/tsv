<script lang="ts">
	// A curried chain whose outer arrow's empty parameter list holds a block comment hugs as a
	// lone arrow does: the hug is measured to the list's opening paren, the list breaking open
	foo('ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', (
		/* c */
	) => (b) => {
		a();
	});

	// one column more breaks every argument out
	foo(
		'dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd',
		(/* c */) => (b) => {
			a();
		}
	);
</script>
