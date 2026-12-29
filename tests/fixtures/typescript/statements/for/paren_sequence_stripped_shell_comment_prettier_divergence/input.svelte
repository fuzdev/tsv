<script lang="ts">
	// A comment in a stripped shell below a parenthesized sequence's last operand prints once,
	// inside the pair that sequence keeps: an assignment clause, the shell ending a binary chain.
	for (
		k =
			(
				b, x + a // c1
			);
		;
	) {
		fn();
	}

	// A declarator.
	for (
		let k =
			(
				b, x + a // c2
			);
		;
	) {
		fn();
	}

	// A sequence clause's operand.
	for (
		a,
			(
				b, x + c // c3
			);
		;
	) {
		fn();
	}

	// At the end of a deeper sequence.
	for (
		a,
			(
				b, (d, c) // c4
			);
		;
	) {
		fn();
	}

	// An own-line block.
	for (
		a,
			(
				b, (d, c)
				/* c5 */
			);
		;
	) {
		fn();
	}
</script>
