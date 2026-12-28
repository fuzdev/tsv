<script lang="ts">
	// A directive on a line of its own ahead of a sequence's first operand leads the pair the
	// sequence prints and freezes it, while a line comment behind the last operand stays inside
	for (
		let i =
			// prettier-ignore
			(
				a   +   b, c // c1
			);
		;
	) {
		fn();
	}
	for (
		let i =
			/* prettier-ignore */
			(
				a   +   b, c // c2
			);
		;
	) {
		fn();
	}

	// The directive inside the first operand's pair freezes that operand alone
	for (
		let i =
			// prettier-ignore
			(
				a   +   b, c + d // c3
			);
		;
	) {
		fn();
	}

	// and holds the comments in that operand's own pairs
	for (
		let i =
			// prettier-ignore
			(
				((// c4
		a).b, c   +   d),
				e // c5
			);
		;
	) {
		fn();
	}
</script>
