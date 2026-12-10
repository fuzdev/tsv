<script lang="ts">
	// a directive trailing an opening paren is inert in either spelling — the comment stays
	// on the paren line, the list breaks below it and the first item formats normally
	f(
		// prettier-ignore
		x   +   1,
		b
	);
	f(
		/* prettier-ignore */
		x   +   1,
		b
	);
	new Foo(
		/* prettier-ignore */
		x   +   1,
		b
	);
	function g(
		/* prettier-ignore */
		a = x   +   1,
		b: B
	) {}
</script>
