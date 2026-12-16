<script lang="ts">
	// 100 chars — the declarator fits on its clause line
	for (
		let a = (cccccccccccccccccccccc ? aaaaaaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbbbbbb)();
		;
	) {}

	// 101 chars — the parens expand, as for a statement-level declarator
	for (
		let b = (
			cccccccccccccccccccccc ? aaaaaaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		)();
		;
	) {}

	// a branch that breaks: the ternary indents inside the expanded parens
	for (
		let c = (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		)(arg1, arg2);
		;
	) {}

	// every declaration kind, a later declarator, and the other spine shapes
	for (
		const d = new (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		)();
		;
	) {}
	for (
		var e = (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		) as T;
		;
	) {}
	for (
		let i = 0,
			f = (
				cond
					? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
					: y
			)!;
		;
	) {}
	for (
		let g = (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		)
			.aaaa()
			.bbbb()
			.cccc();
		;
	) {}

	// an assignment clause is the assignment's value position
	for (
		x = (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		)();
		;
	) {}

	// NOT a value position: a `for…of` iterable and the test clause hang the arms under the `(`
	for (const h of (cond
		? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		: y)()) {
	}
	for (
		;
		(cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y)();
	) {}
</script>
