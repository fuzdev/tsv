<script lang="ts">
	// A directive behind the `?.` of a numeric lookup: a `//` ended the object's line, so it
	// stays behind the `?.`, where it freezes nothing
	const a = arr
		.b() // c
		?.// prettier-ignore
		[0];
	const d = arr
		.b() // c
		?./* prettier-ignore */ [0];
	const e = arr // c
		?.// prettier-ignore
		[0];
	arr
		.b() // c
		?.// prettier-ignore
		[0];
	g(
		arr
			.b() // c
			?.// prettier-ignore
			[0].f
	);

	// ahead of a call, and of a `!`
	const h = arr
		.b() // c
		?.// prettier-ignore
		[0]();
	const i = arr
		.b() // c
		?./* prettier-ignore */ [0].f();
	const j = arr
		.b() // c
		?.// prettier-ignore
		[0]!;

	// a plain comment beside it
	const l = arr
		.b() // c
		?./* d */ // prettier-ignore
		[0];
</script>
