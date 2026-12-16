<script lang="ts">
	// 100 chars — the call fits on one line after the key's own assignment
	x[(k = 1)] = (cccccccccccccccccccccc ? aaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)();

	// 101 chars — the parens still expand: the assignment in the key is not the value position
	x[(k = 1)] = (
		cccccccccccccccccccccc ? aaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
	)();

	// The same after the key's assignment for a cast operand and a non-null operand
	x[(k = 1)] = (
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y
	) as T;
	x[(k = 1)] = (
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			: y
	)!;

	// A chain base expands though a value position inside its own branch is built first
	const a = (
		cond
			? (k =
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa + bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
			: y
	)()
		.aaaa()
		.bbbb()
		.cccc();
	const b = (
		cond
			? () => {
					return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;
				}
			: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
	)
		.aaaa()
		.bbbb()
		.cccc();

	// ... and though a callback later in the chain holds one
	const c = (
		cond ? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
	)
		.map((x) => {
			return x;
		})
		.filter(Boolean);
	const d = (
		cond ? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
	)!
		.map((x) => {
			const z = x;
			return z;
		})
		.filter(Boolean);
	function fn1() {
		return (
			cond ? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		)()
			.map((x) => {
				return x;
			})
			.filter(Boolean);
	}
	async function fn2() {
		await (
			cond ? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa : bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		)[k]
			.then((x) => {
				return x;
			})
			.catch(fn);
	}
</script>
