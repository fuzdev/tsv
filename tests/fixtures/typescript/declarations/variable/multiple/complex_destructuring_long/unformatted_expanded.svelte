<script lang="ts">
	// A pattern of three properties, one renamed or with a default, is laid out by its own width
	const a1 = 1,
		{
			x: b1,
			y: c1,
			z: d1
		} = e;
	let {
			a2,
			b2 = 1,
			c2
		} = e,
		d2 = 1;

	// The whole declarator at 100 stays on the line
	const a3 = 1,
		{ x: b3, y: c3, z: d3 } = eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee;

	// At 101 the pattern breaks
	const a4 = 1,
		{ x: b4, y: c4, z: d4 } = eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee;

	// Shorthands alone, and two properties
	const a5 = 1,
		{
			b5,
			c5,
			d5
		} = e;
	const a6 = 1,
		{
			x: b6,
			c6
		} = e;
</script>
