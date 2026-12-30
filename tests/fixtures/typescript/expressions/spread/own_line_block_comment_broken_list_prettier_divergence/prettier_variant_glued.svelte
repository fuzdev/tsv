<script lang="ts">
	// A single-line block comment behind a spread's `...` shares the argument's line in a list
	// that breaks too, whatever line it was written on

	// broken by another argument, element, or property
	fn(
		.../* c */
		a,
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		ccccccccccccccccccccccccccccccccccccccccccccc
	);
	const d = [
		.../* c */
		a, // e
		f
	];
	const g = {
		.../* c */
		a,
		h
	};

	// a bundler annotation the same way
	fn(
		.../* @__PURE__ */
		foo(), // i
		h
	);

	// CONTROL: a JSDoc cast keeps the author's break ahead of its parentheses
	fn(
		.../** @type {T} */
		(a || f), // j
		h
	);

	// broken by the argument's width
	fn(
		.../* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(ccccccccccccccccccccccc, ddddddddddddddddddddddd)
	);

	// a blank line below the comment
	fn(
		.../* c */

		a
	);

	// an argument that breaks whatever the width keeps the author's break
	fn(
		.../* c */
		foo({
			a: 1
		})
	);
</script>
