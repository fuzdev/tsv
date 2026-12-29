<script lang="ts">
	// Two comparisons in comma siblings, with an arrow function whose block body passes another
	// arrow function between them
	fn(
		a < b,
		() => {
			g((c) => d);
		},
		e > (f, g)
	);
	fn(
		a < b,
		() => {
			g(h, (c) => d);
		},
		e > (f, g)
	);
	fn(
		a < b,
		() => {
			g((c) => {});
		},
		e > (f, g)
	);
	fn(
		a < b,
		() => {
			g<T>((c) => d);
		},
		e > (f, g)
	);
	fn(
		a < b,
		() => {
			g((c) => (c ? d : h));
		},
		e > (f, g)
	);
	fn(
		a < b,
		() => {
			g((c) => {
				return d;
			});
		},
		e > (f, g)
	);
	fn(
		a < b,
		() => {
			g((c) => d).h();
		},
		e > (f, g)
	);
	// Behind a conditional's `?`
	fn(
		a < b,
		() => {
			g ? (c) => d : h;
		},
		e > (f, g)
	);
	const x = [
		a < b,
		() => {
			g((c) => d);
		},
		e > (f, g)
	];
</script>
