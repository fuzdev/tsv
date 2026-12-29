<script lang="ts">
	// A comment inside a pair the output drops waits for the line's end, so a block behind the
	// comma leads the next item instead of printing ahead of it
	const a = [
		x +
			b /* c2 */, // c1
		c
	];
	const d = [
		x +
			e /* c2 */,
			/* c1 */
		f
	];
	const {
		k = x +
			l /* c2 */,
			/* c1 */
		m
	} = n;

	const o = [
		(p,
		q) /* c2 */, // c1
		r
	];
	const s = [
		(t,
		u) /* c2 */,
		/* c1 */
		v
	];

	type A = B<
		C, // c1
		/* c2 */
		D
	>;
	type E = F<
		G /* c2 */,
		// c1
		H
	>;

	enum I {
		J = 1 +
			2 /* c2 */,
			/* c1 */
		K
	}

	// Whatever stands between the dropped pair and the comma
	const L = [
		(x +
			M) * // c1
			y /* c2 */,
		N
	];
	const O = [
		(x +
			P) as Q /* c2 */,
			/* c1 */
		R
	];
	const S = [
		x?.[
			y +
				T // c1
		] /* c2 */,
		U
	];

	// A pair in a type, and one nested in another
	const V = [
		x as W /* c1
		c1 */ /* c2 */,
		X
	];
	const Y = [
		x +
			y *
				(z -
					Z) /* c2 */, // c1
		aa
	];

	// In an object literal and an array pattern
	const bb = {
		cc:
			x +
			dd /* c2 */, // c1
		ee
	};
	const [
		ff = x +
			gg /* c2 */, // c1
		hh
	] = n;

	// A pair floated past a sequence's own, with more of the item behind it
	const jj = [
		(p,
		q) * t /* c2 */, // c1
		s
	];
	const kk = [
		(p,
		q) && t /* c2 */, // c1
		s
	];
	const mm = [
		(p,
		q) as T | U /* c2 */, // c1
		s
	];

	// A call that prints the comment inside itself, behind the pair it drops
	const oo = [
		fn(
			x +
				y // c1
		) /* c2 */,
		s
	];

	// A multi-line block ahead of the comma leaves nothing held, so the block stays on the comma's line
	const pp = [
		fn(
			x +
				y // c1
		) /* c2
		c2 */ /* c3 */,
		s
	];
	const qq = {
		rr: fn(
			x +
				y // c1
		) /* c2
		c2 */ /* c3 */ /* c4 */,
		s
	};
</script>
