<script lang="ts">
	// A blank line the author left above an own-line comment in a statement's
	// content→`;` gap survives the terminator — whichever side of the `;` a
	// same-line block on that content's own line would bind to.
	import a = B.C

	/* a */;

	export as namespace D

	/* d */;

	class F {
		g = 1

		/* g */;
	}

	// The same with another comment below the `;`.
	fn(a)

	// h
	;
	// i
	fn(b);
	switch (a) {
		case 1:
			fn(a)

			// h
			;
			// i
			fn(b);
	}

	const e = 1

	/* e */;
</script>
