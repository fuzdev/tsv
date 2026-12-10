<script lang="ts">
	// line comment trailing a type literal `{` - single member
	type A = {
		// c1
		a: number;
	};

	// line comment trailing a type literal `{` - multiple members
	type B = {
		// c2
		b: number;
		c: string;
	};

	// block comment trailing the `{`, then own-line leading comment
	type C = {
		/* brace */
		// lead
		d: boolean;
	};

	// an author blank BELOW the pulled comment survives — the blank is authorship, not
	// the container's leading gap
	type D = {
		// c3

		e: number;
	};

	// the same, with the block spelling (an own-line comment is what pulls a block onto
	// the `{` line)
	type E = {
		/* brace2 */

		// lead
		f: string;
	};

	// the blank ABOVE the comment is a different question and stays erased — it sits
	// against the delimiter, where both formatters drop it at every bracket
	type F = {
		// c4
		g: boolean;
	};

	// a block comment trailing the `{` with the first member on a later line stays on the `{`
	// line too — the literal keeps its authored expansion, so it breaks anyway
	type G = {
		/* c5 */
		h: number;
	};

	// a doc block, two blocks, and a block running over several lines
	type H = {
		/** c6 */
		i: number;
	};
	type I = {
		/* c7 */ /* c8 */
		j: number;
	};
	type J = {
		/* c9
		continued */
		k: number;
	};

	// several members
	type W = {
		/* c18 */
		w: number;
		x: string;
	};

	// the block spelling of the blank below the pulled comment
	type K = {
		/* c10 */

		l: number;
	};

	// every type-literal position takes the same rule
	const m: {
		/* c11 */
		m: number;
	} = v;
	function n(): {
		/* c12 */
		n: number;
	} {}
	type O = {
		o: {
			/* c13 */
			p: number;
		};
	};
	let q: Array<{
		/* c14 */
		q: number;
	}>;
	type R = S & {
		/* c15 */
		r: number;
	};
	function t(a: { /* c16 */ t: number; u: string }) {}

	// control: a block on the `{` line with the first member beside it stays inline
	type V = { /* c17 */ v: number; w: string };
</script>
