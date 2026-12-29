<script lang="ts">
	// A block behind a multi-line one stays on the comma's line with it, and the next item goes below
	const a = [
		b
		, /* c1
c1 */ /* c2 */
		c
	];
	const d = {
		e, /* c1
c1 */ /* c2 */
		f
	};
	const {
		g, /* c1
c1 */ /* c2 */
		h
	} = i;
	const [
		j, /* c1
c1 */ /* c2 */
		k
	] = l;
	enum A {
		B, /* c1
c1 */ /* c2 */
		C
	}
	(m, /* c1
c1 */ /* c2 */
		n);
	new D(
		o, /* c1
c1 */ /* c2 */
		p
	);

	type E = [
		F, /* c1
c1 */ /* c2 */
		G
	];
	type H = I<
		J, /* c1
c1 */ /* c2 */
		K
	>;
	type L<
		M, /* c1
c1 */ /* c2 */
		N
	> = 1;

	function q(
		r, /* c1
c1 */ /* c2 */
		s
	) {}
	type O = (
		t: P, /* c1
c1 */ /* c2 */
		u: Q
	) => R;
	interface S
		extends
			T, /* c1
c1 */ /* c2 */
			U {}
	class V
		implements
			W, /* c1
c1 */ /* c2 */
			X {}

	let v = 1, /* c1
c1 */ /* c2 */
		w = 2;
	let x, /* c1
c1 */ /* c2 */
		y;
	for (
		let z = 1, /* c1
c1 */ /* c2 */
			aa = 2;
		;
	) {}

	// An item that ends on a multi-line comment holds nothing back past it
	type Y = [
		((
			Z | AA // c0
		)[] /* c1
c1 */), /* c2 */
		BB
	];

	// A line comment behind the multi-line one stays on its line too
	const bc = [
		bd, /* c1
c1 */ // c2
		be
	];
	bf(
		bg, /* c1
c1 */ // c2
		bh
	);
	type BI = [
		BJ, /* c1
c1 */ // c2
		BK
	];
</script>
