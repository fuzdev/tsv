<script lang="ts">
	// A wrapped chain value keeps an own-line `//` where it was written, ahead of a member the
	// chain does not call, and the head stays on the `=` line

	// Unwrapped
	v = x
		// c
		.a.b();

	// `await`
	v = await x
		// c
		.a.b();

	// `!`
	v = !x
		// c
		.a.b();

	// `-`
	v = -x
		// c
		.a.b();

	// `typeof`
	v = typeof x
		// c
		.a.b();

	// Declarator
	const v1 = await x
		// c
		.a.b();

	// Non-null callee
	v = await x
		// c
		.a!();
</script>
