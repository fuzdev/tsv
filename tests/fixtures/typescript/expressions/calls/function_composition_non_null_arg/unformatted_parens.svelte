<script lang="ts">
	// A `!` asserts a type: a call argument that wraps a callback is composition with or without it
	declOf(
		(result.modules.find((m) => m.path === 'deep.ts'))!,
		'd'
	);
	declOf(
		modules.find((m) => m)!!,
		'd'
	);
	declOf(
		modules?.find((m) => m)!,
		'd'
	);
	declOf(
		'd',
		modules.find((m) => m)!
	);
	declOf(
		modules.find(function (m) {
			return m;
		})!,
		'd'
	);
	isEqual(
		a.map((x) => x)!,
		b.map((x) => x)!
	);
	new Decl(
		modules.find((m) => m)!,
		'd'
	);
	new Decl(
		modules.find((m) => m)!,
		'd' /* deep */
	);
	registry.get().declOf(
		modules.find((m) => m)!,
		'd'
	);
	registry
		.get()
		.scope()
		.declOf(
			modules.find((m) => m)!,
			'd'
		);
	const decl = declOf(
		modules.find((m) => m)!,
		'd'
	);

	// The same calls without the `!`
	declOf(
		modules.find((m) => m),
		'd'
	);
	new Decl(
		modules.find((m) => m),
		'd'
	);

	// Not a call under the `!`: these stay on one line
	declOf(modules.find((m) => m)!.decl, 'd');
	declOf(modules.find((m) => m) as Decl, 'd');
	declOf(modules.find((m) => m)!);
	declOf(modules.items!, 'd');
</script>
