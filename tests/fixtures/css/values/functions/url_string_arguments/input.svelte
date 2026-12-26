<style>
	a {
		/* a comma behind the string separates its arguments, as in any function */
		background: url('a.png', 'b');
		background: url('a.png', b);
		background: url('a.png', 'b', c);
		/* among other values */
		background: red url('a.png', 'b') no-repeat;
		background: red, url('a.png', 'b');
		/* any casing of the name */
		background: URL('a.png', 'b');
		/* another function behind the comma */
		background: url('a.png', fn(1.5, 'b'));
		/* a custom property */
		--b: url('a.png', 'b');
	}
</style>
