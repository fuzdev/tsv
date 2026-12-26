<script lang="ts">
	// A module path call with a comment in its callee breaks at the comment, and the head stays on
	// the `=` line

	// `require.resolve()`, own-line `//`
	const v1 = require
		// c
		.resolve('x');

	// `require.resolve()`, same-line `//`
	const v2 = require // c
		.resolve('x');

	// `require.resolve()`, block
	const v3 = require /* c */
		.resolve('x');

	// `await import()`, `//`
	const v4 = await // c
		import('x');

	// Assignment
	v5 = require
		// c
		.resolve('x');

	v6 = await // c
		import('x');
</script>
