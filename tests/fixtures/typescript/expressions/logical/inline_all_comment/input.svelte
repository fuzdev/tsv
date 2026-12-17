<script>
	// An own-line comment ahead of a hugged operand keeps the continuation indent, even when
	// every operator hugs
	const a = b ??
		// c
		[1, 2] ?? [3, 4];
	x = b ??
		/* c */
		{ k: 1 } ?? { j: 2 };
	f(
		b ??
			// c
			[1, 2] ?? [3, 4]
	);
	const e = b ?? [1, 2] ??
		// c
		[3, 4];
	const d = b ??
		// c
		[1, 2];
</script>
