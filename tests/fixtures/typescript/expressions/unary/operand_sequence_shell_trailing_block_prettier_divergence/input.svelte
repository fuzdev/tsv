<script lang="ts">
	// A block comment ending a redundant pair around the last operand of a sequence a prefix
	// operator takes trails the sequence's own pair, inside the operator's.
	void ((a, b) /* c1 */);

	typeof ((a, b) /* c2 */);

	!((a, b) /* c3 */);

	-((a, b) /* c4 */);

	~((a, b) /* c5 */);

	+((a, b) /* c6 */);

	delete ((a, b) /* c7 */);

	// Nested in an expression.
	f(void ((a, b) /* c8 */));

	f(void ((a, b) /* c9 */), c);

	x = !((a, b) /* c10 */);

	const y = !((a, b) /* c11 */);

	!void ((a, b) /* c12 */);

	void ((a, b) /* c13 */) + c;

	() => !((a, b) /* c14 */);

	if (!((a, b) /* c15 */)) {
	}

	`${void ((a, b) /* c16 */)}`;

	// Down the last operand: a second pair, a nested sequence, its right spine.
	void ((a, b) /* c17 */);

	void ((a, (b, c)) /* c18 */);

	void ((a, b + c) /* c19 */);

	// A run of blocks, and a multi-line one.
	void ((a, b) /* c20 */ /* d */);

	void (
		(a, b) /* c21
		 */
	);

	// Under another operator, and as the head of a larger expression.
	-(-((a, b) /* c22 */));

	void ((a, b) /* c23 */) as T;

	(void ((a, b) /* c24 */)).c;

	x = !((a, b) /* c25 */) || c;

	// A second comment behind the pair, and a comment ahead of the operand.
	void ((a, b) /* c26 */ /* d */);

	void (/* d */ (a, b) /* c27 */);

	// A pair around an operand that is not the last holds its comment ahead of the comma.
	void (a, b /* c28 */, c);

	// An operand a directive freezes prints its own pair.
	void (
		a,
		// prettier-ignore
		b  +  (c /* c29 */)
	);

	void (
		// prettier-ignore
		(a,  (b /* c30 */))
	);

	// A run that opens with a line comment, or on a line of its own, defers past the line.
	void (a, b); // c31

	void (a, b);
	/* c32 */
	// d
</script>
