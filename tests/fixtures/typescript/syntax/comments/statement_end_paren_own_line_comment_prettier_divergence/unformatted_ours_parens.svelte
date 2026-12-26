<script lang="ts">
	// An own-line comment written last inside a stripped shell whose `)` ends a statement's value
	// prints on a line of its own past the `;`, at the statement's indent, in one pass.
	q = x + (y
	// c
	);

	x = y + (z * w
	/* c1 */
	);

	x = y + (z * w // c1
	// c2
	);

	a && (b || (c
	/* c */
	));

	q = a + (b

	// c
	);

	const v = a + (b
	// c
	);

	const f = () => a + (b
	/* c */
	);

	// A block with a `//` behind it trails the `;` in source order.
	x = a + (b /* c */ // d
	);

	if (t) q = a + (b
	// c
	);

	if (t) q = a + (b
	// c
	);
	else r();

	while (t) q = a + (b
	/* c */
	);

	if (t) q = a + (b

	// c
	);

	function h() {
		if (t) q = a + (b
		// c
		);
	}

	if (t) q = a + (b
	// c
	); /* e */

	switch (k) {
		case 1:
			q = a + (b
			// c
			); /* e */
			break;
	}

	function* g() {
		yield a && (b || (c
		// c
		));
	}

	class A {
		p = a + (b
		// c
		);

		q = a && (b || (c // c1
		// c2
		));
	}

	export default a && (b || (c
	// c
	));

	// The inner of two pairs closes on a line of its own, which is no blank line.
	while (t) q = a + ((b
	)
	// c
	);
</script>
