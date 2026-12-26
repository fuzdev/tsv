<script lang="ts">
	// A `require()` with a comment behind its path breaks after the `=` as any call does when the
	// line up to `(` is over width

	// Line comment, `(` line at 100
	const v1aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = require(
		'x' // c
	);

	// Line comment, `(` line at 101
	const v2aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		require(
			'x' // c
		);

	// Block comment, `(` line at 100
	const v3aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = require(
		'x' /* c */
	);

	// Block comment, `(` line at 101
	const v4aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		require('x' /* c */);

	// Object pattern, which stays whole, `(` line at 100
	const { v5aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b5 } = require(
		'x' // c
	);

	// Object pattern, which stays whole, `(` line at 101
	const { v6aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, b6 } =
		require(
			'x' // c
		);

	// Assignment, `(` line at 100
	v7aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = require(
		'x' // c
	);

	// Assignment, `(` line at 101
	v8aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		require(
			'x' // c
		);
</script>
