<script lang="ts">
	// 100 chars — the branch's binary stays on its line
	(cond
		? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + cccccccccccccccccccccccccccccccccccccccccccccc
		: y)();

	// 101 chars — the binary breaks, its continuation two levels past the `?`
	(cond
		? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa +
				ccccccccccccccccccccccccccccccccccccccccccccccc
		: y)();

	// A `new` callee, a callee a member follows, and a callee in a value position
	new (cond
		? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa +
				ccccccccccccccccccccccccccccccccccccccccccccccc
		: y)();
	(cond
		? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa +
				ccccccccccccccccccccccccccccccccccccccccccccccc
		: y)().prop;
	const x = (
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa +
					ccccccccccccccccccccccccccccccccccccccccccccccc
			: y
	)();

	// A test binary takes the same continuation indent
	(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa &&
		cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
		? y
		: z)();

	// A member chain in the test breaks at every call, the statement's short-head merge not
	// reaching inside the callee
	(z
		.aaaaaaaaaaaaaaaaaaaa()
		.bbbbbbbbbbbbbbbbbbbbbbbbbbb()
		.ccccccccccccccccccccccccccc()
		.dddddddddddddddddddddd()
		? a
		: b)();
</script>
