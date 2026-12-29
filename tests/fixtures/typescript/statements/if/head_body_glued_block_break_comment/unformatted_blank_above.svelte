<script>
	// A block glued to the body below the `)` keeps the break
	if (a)

		/* c */ fn();

	// Consequent, else-if and alternate
	if (a)

		/* c */ fn();
	else if (b)
		/* c */ fn();
	else

		/* c */ fn();

	// Alternate after a block
	if (a) {
		fn();
	} else

		/* c */ fn();

	// Alternate below a comment ahead of `else`
	if (a) {
		fn();
	}
	// c1
	else

		/* c2 */ fn();

	// JSDoc cast
	if (a)

		/** @type {T} */ (b).c();
	else

		/** @type {T} */ (b).c = 1;

	// The body's own kinds
	if (a)

		/* c */ b = 1;
	if (a)

		/* c */ b ? fn() : fn2();
	if (a)

		/* c */ !b;
	if (a)

		/* c */ (b) => b;
	if (a)

		/* c */ (() => {
			fn();
		})();

	// Nested
	if (a)
		if (b)
			/* c */ fn();
	fn(() => {
		if (a)

			/* c */ fn();
	});

	// Control - on the header's line the block stays there
	if (a) /* c */ fn();
	else /* c */ fn();
</script>
