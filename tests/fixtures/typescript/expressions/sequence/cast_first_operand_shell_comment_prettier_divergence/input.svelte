<script lang="ts">
	// A comment in the pair the author wrote around a cast sequence's first operand follows the
	// comment ahead of that pair, inside the one pair the sequence prints
	const a1 = (
		/* c1 */
		/* c2 */
		a, b
	) as A;
	const a2 = (
		/* c3 */
		// c4
		a, b
	) as A;
	const a3 = ( // c5
		/* c6 */
		a, b
	) as A;
	const a4 = ( // c7
		// c8
		a, b
	) satisfies A;

	// Two blocks on the operand's line open the pair, as they do with no inner pair
	const b1 = (
		/* c9 */ /* c10 */ a, b
	) as A;
	const b2 = (
		/* c11 */ /* c12 */ a, b
	) satisfies A;
	const b3 = (
		/* c13 */ /* c14 */ a, b
	) as A;

	// Below a member or a call that is the first operand
	const c1 = (
		/* c15 */
		// c16
		a.b, c
	) as A;
	const c2 = (
		/* c17 */
		// c18
		a(), c
	) as A;

	// A bundler annotation and a JSDoc type keep their place ahead of the operand
	const d1 = (
		/* c19 */
		/* @__PURE__ */
		a(), b
	) as A;
	const d2 = (
		/* c20 */ /* @__PURE__ */ a(), b
	) as A;
	const d3 = (
		/* c21 */
		/** @type {A} */
		a, b
	) as A;

	// CONTROL: with no comment ahead of the inner pair, its comment leads the sequence's pair
	const e1 =
		/* c22 */
		(a, b) as A;
	const e2 =
		// c24
		(a, b) as A;

	// CONTROL: one block glued to the operand stays inside the flat pair
	const f1 = (/* c25 */ a, b) as A;

	// A first operand that prints a pair of its own: the run leads that pair
	const g1 = (
		/* c26 */
		/* c27 */
		(a = b), c
	) as A;

	// but a JSDoc type stays inside it, where it casts nothing, and only the other comment
	// counts toward opening the sequence's pair
	const g2 = (/* c28 */ (/** @type {A} */ a = b), c) as A;
	const g3 = (
		/* c29 */
		(/** @type {A} */ a = b), c
	) as A;

	// A JSDoc cast of the operand keeps its own pair
	const g4 = (
		/* c30 */ /** @type {A} */ (a), b
	) as A;

	// CONTROL: a block glued inside the operand's own pair doesn't open the sequence's
	const g5 = (/* c31 */ (/* c32 */ a = b), c) as A;

	// nor one inside a pair further down the operand
	const g6 = (/* c33 */ (/* c34 */ function () {})(), c) as A;

	// A multi-line block behind the JSDoc type stays behind it
	const g7 = (
		/* c35 */
		(/** @type {A} */ /* c36
		c37 */ a,
		b),
		c
	) as A;

	// A cast that is itself a first operand: the comment leads the outer sequence's pair
	const g8 =
		// c38
		((a, b) as A, c);
</script>
