<script lang="ts">
	// A logical operand holding a block-bodied function, as a member-chain call's sole argument: the
	// argument breaks out of the parens, and at 100 its flat line up to the body's `{` fits
	obj.a().b(
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa &&
			function () {
				return b;
			}
	);

	// At 101 that line does not fit; the argument still breaks out and the chain stays on one line,
	// since the broken argument list ends the chain's line at its `(`
	obj.a().b(
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa &&
			function () {
				return b;
			}
	);

	// The function as a conditional's branch, at 100
	obj.a().b(
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
			: function () {
					return b;
				}
	);

	// At 101
	obj.a().b(
		cond
			? aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
			: function () {
					return b;
				}
	);
</script>
