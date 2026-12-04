<script>
	// Two `//` comments written inside and after a stripped shell at a statement's end keep a
	// line each.
	const v = b && ([1]
	// c
	) // e

	q = a + (b
	// c
	); // e

	class A {
		p = a + (b
		// c
		) // e
	}

	// A block written after the `)` keeps its place behind the run, on a line of its own.
	r = a + (b // c
	) /* e */;

	export default a + (b // c
	); /* e */

	switch (k) {
		case 1:
			q = a + (b // c
			); /* e */
	}

	// A run ending in a block leaves its line open: a comment written after the `)` joins it.
	q = a + (b
	/* c */
	); // e

	q = a + (b /* x
	y */ /* z */); // e
</script>
