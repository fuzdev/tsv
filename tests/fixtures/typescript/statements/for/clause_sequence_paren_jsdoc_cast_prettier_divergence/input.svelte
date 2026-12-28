<script>
	// A JSDoc type in the pair around a sequence's first operand casts nothing. Ahead of the
	// sequence's pair it would cast the sequence, so it stays inside, against the operand
	for (
		let i =
			(
				/** @type {A} */ a, b // c1
			);
		;
	) {
		fn();
	}

	// The comment ahead of it still leads the pair
	for (
		let i =
			// c2
			(
				/** @type {A} */ a, b // c3
			);
		;
	) {
		fn();
	}

	// An operand that prints a pair of its own holds it inside that pair
	for (
		let i =
			(
				(/** @type {A} */ a = b), c // c4
			);
		;
	) {
		fn();
	}
	for (
		let i =
			(
				(/** @type {A} */ a, b), c // c5
			);
		;
	) {
		fn();
	}

	// CONTROL: a cast of the operand still casts the operand
	for (
		let i =
			(
				/** @type {A} */ (a), b // c6
			);
		;
	) {
		fn();
	}
</script>
