<script lang="ts">
	// 100 chars — the call fits on one line
	const a = (cccccccccccccccccccccccccc ? aaaaaaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbb)();

	// 101 chars — the parens expand and the ternary stays inline inside them
	const b = (
		cccccccccccccccccccccccccc ? aaaaaaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbbb
	)();

	// A branch that breaks: the ternary indents inside the expanded parens
	const c = (
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y
	)(arg1, arg2);

	// A `new` callee, an optional call, and explicit type arguments take the same pair
	const d = new (
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y
	)();
	const e = (
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y
	)?.();
	const f = (
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y
	)<T>();

	// Every value position of the rule: assignment, return, throw, await, a unary, yield
	x = (
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y
	)();
	function fn1() {
		return (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		)();
	}
	function fn2() {
		throw new (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		)();
	}
	async function fn3() {
		await (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		)();
	}
	function* fn4() {
		void (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		)();
		yield (
			cond
				? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
				: y
		)();
	}

	// Elsewhere the `?`/`:` arms hang under the `(` and the `)` stays on the last arm
	(cond
		? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		: y)();
	fn(
		(cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y)()
	);
	const g = {
		prop: (cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y)()
	};
</script>
