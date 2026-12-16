<script>
	// Binary chains in an array element ternary's branches - fit at 100 (inline)
	const x1 = [
		a < 0.5
			? a * bbbbb(ccccccccccc, ddddddddddddddddd) * eeeee(ffffffffffff, ggggggggggggggggggggg) + 1.0
			: a * bbbbb(ccccccccccc, ddddddddddddddddd) * eeeee(ffffffffffff, ggggggggggggggggggggg) + 1.0
	];

	// 101 - the chains break, each continuation flush with its first operand
	const x2 = [
		a < 0.5
			? a * bbbbb(cccccccccccc, ddddddddddddddddd) * eeeee(ffffffffffff, ggggggggggggggggggggg) +
				1.0
			: a * bbbbb(cccccccccccc, ddddddddddddddddd) * eeeee(ffffffffffff, ggggggggggggggggggggg) +
				1.0
	];

	// Binary chain in an array element ternary test - breaks, flush
	const x3 = [
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa +
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			? c
			: d,
		e
	];

	// A later element, the call argument's operand a template literal with a substitution
	const x4 = [
		a,
		b
			? cccccccccccccccc +
				ddddddddddddddddddddddddddddddd(eeeeeeeeeeeeee).fff(`\n${ggggggg.hhhhhh(iiiiiiiiii)}`)
			: `jjjj`
	];
</script>

{[
	a
		? bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb +
			cccccccccccccccccccccccccccccccccccccccccccccccccccc
		: d
]}
