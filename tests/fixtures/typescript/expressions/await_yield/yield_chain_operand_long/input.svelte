<script>
	function* g() {
		// A yield operand's chain breaks inside a pair, as a `return` argument's does - both
		// share one argument printer
		const a = yield (
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb ?? cccccccccccccccccccccccccccccc ?? ddd
		);

		// The delegating spelling takes the same shape
		const b = yield* (
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb ?? cccccccccccccccccccccccccccccc ?? ddd
		);

		// 100 chars - stays inline
		const c = yield bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb ?? cccccccccccccccccccccccccccc ?? ddd;

		// 101 chars - the pair breaks open
		const d = yield (
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb ?? ccccccccccccccccccccccccccccc ?? ddd
		);
	}
</script>
