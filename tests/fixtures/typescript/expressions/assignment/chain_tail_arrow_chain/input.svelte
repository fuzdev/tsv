<script lang="ts">
	// An arrow chain ending an assignment chain takes a line of its own at any width
	a =
		b =
		c =
			(x) => (y) =>
				z;
	a =
		b =
		c =
			(x) => (y) =>
				fn(x, y);

	// A body that stays on the arrow's line
	a =
		b =
		c =
			(x) => (y) => ({ x, y });
	a =
		b =
		c =
			(x) => (y) => {
				fn(x, y);
			};

	// Three arrows
	a =
		b =
		c =
			(x) => (y) => (z) => {
				fn(x, y, z);
			};

	// Heads that each take a line
	a =
		b =
		c =
			({ x }) =>
			(y) =>
				z;
	a =
		b =
		c =
			(x: X): Y =>
			(y) =>
				z;

	// Other operators
	a =
		b ??=
		c ||=
			(x) => (y) =>
				z;

	// Two segments, or one arrow: not broken
	a = b = (x) => (y) => z;
	const g = (a = (x) => (y) => z);
	a = b = c = (x) => z;
</script>
