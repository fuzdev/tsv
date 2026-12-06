<script>
	function* g() {
		// a sequence operand hangs inside the pair, one operand a line
		yield (
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		);

		// 100 chars - stays inline
		x = yield (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);

		// 101 chars - the pair breaks open
		x = yield (
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		);

		// an arithmetic chain breaks inside the pair too
		x = yield (
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa * bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb +
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		);

		// a prefix operator's sequence operand hangs the same way
		x = void (
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		);
	}
</script>
