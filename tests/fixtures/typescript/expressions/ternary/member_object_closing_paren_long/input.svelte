<script lang="ts">
	// 100 chars — the chain fits on one line
	(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc ? aaaaaaaaa : bbbbbbbb).d.e();

	// 101 chars — the arms break with the `)`, though the ternary alone fits on the `(` line
	(ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		? aaaaaaaaa
		: bbbbbbbb
	).d.e();

	// A bare member, an optional member, a non-null member, and a longer chain
	(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		? aaaaaaaaa
		: bbbbbbbb
	).prop;
	(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		? aaaaaaaaa
		: bbbbbbbb
	)?.prop.call();
	(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		? aaaaaaaaa
		: bbbbbbbb
	).prop!;
	(ccccccccccccccccccccccccccccccccccccccccccccccccccccc
		? aaaaaaaaa
		: bbbbbbbb
	).aaaaa.bbbbb.ccccc();

	// A nested alternate and a nested consequent break with it
	(ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		? aaaaaaaaa
		: cond
			? x
			: y
	).d.e();
	(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		? cond
			? x
			: y
		: bbbbbbbb
	).d.e();

	// A test position, a for-of head, a for test clause, and a call argument
	if (
		(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			? aaaaaaaaa
			: bbbbbbbb
		).d.e()
	) {
	}
	for (const x of (ccccccccccccccccccccccccccccccccccccccccccccccccc
		? aaaaaaaaa
		: bbbbbbbb
	).d.e()) {
	}
	for (
		;
		(ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			? aaaaaaaaa
			: bbbbbbbb
		).d.e();
	) {}
	fn(
		(cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			? aaaaaaaaa
			: bbbbbbbb
		).d.e()
	);

	// A value position expands the parens instead
	const v = (
		cccccccccccccccccccccccccccccccccccccccccccccccccccccccccc ? aaaaaaaaa : bbbbbbbb
	).d.e();
</script>
