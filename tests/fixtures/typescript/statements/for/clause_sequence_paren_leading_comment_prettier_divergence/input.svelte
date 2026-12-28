<script lang="ts">
	// A comment on its own line ahead of a sequence's first operand leads the pair the
	// sequence prints, while a line comment after its last operand holds the pair open
	for (
		let i =
			// c1
			(
				(a = b), c // c2
			);
		;
	) {
		fn();
	}

	// A block, a JSDoc block and a run
	for (
		let i =
			/* c3 */
			(
				a, c // c4
			);
		;
	) {
		fn();
	}
	for (
		let i =
			/**
			 * c5
			 */
			(
				a < b, c // c6
			);
		;
	) {
		fn();
	}
	for (
		let i =
			// c7
			// c8
			(
				(a = b), c // c9
			);
		;
	) {
		fn();
	}

	// Ahead of another declarator
	for (
		let i =
				// c10
				(
					(a = b), c // c11
				),
			j = 0;
		;
	) {
		fn();
	}

	// An assignment in each clause
	for (
		i =
			// c12
			(
				(a = b), c // c13
			);
		;
	) {
		fn();
	}
	for (
		;
		(i =
			// c14
			(
				(a = b), c // c15
			));
	) {
		fn();
	}
	for (
		;
		;
		i =
			// c16
			(
				(a = b), c // c17
			)
	) {
		fn();
	}

	// The last operand of a sequence clause
	for (
		x,
			// c18
			(
				(a = b), c // c19
			);
		;
	) {
		fn();
	}

	// A comment ahead of the author's own pair, and one in each of two nested pairs
	for (
		let i = // c20
			// c21
			(
				(a = b), c // c22
			);
		;
	) {
		fn();
	}
	for (
		let i =
			// c23
			// c24
			(
				(a = b), c // c25
			);
		;
	) {
		fn();
	}

	// Below a member or a call that is the first operand
	for (
		let i =
			// c26
			(
				a.b, c // c27
			);
		;
	) {
		fn();
	}
	for (
		let i =
			// c28
			(
				a(), c // c29
			);
		;
	) {
		fn();
	}

	// A block on the line of a pair of the operand's own leads the sequence's pair
	for (
		let i =
			/* c30 */ (
				a, c // c31
			);
		;
	) {
		fn();
	}

	// A bundler annotation
	for (
		let i =
			/* @__PURE__ */
			(
				a(), c // c34
			);
		;
	) {
		fn();
	}

	// CONTROL: a block glued to the operand itself stays inside the pair
	for (
		let i =
			(
				/* c32 */ a, c // c33
			);
		;
	) {
		fn();
	}
</script>
