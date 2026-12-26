<script lang="ts">
	// a directive below a frozen body freezes the next statement of the list, whichever `;`
	// ends the body
	if (a)
		// prettier-ignore
		b( 1 );
	// prettier-ignore
	[c,   d].map( fn );

	if (a) {
	} else
		// prettier-ignore
		b( 1 );
	// prettier-ignore
	[c,   d].map( fn );

	while (a)
		// prettier-ignore
		b( 1 );
	// prettier-ignore
	[c,   d].map( fn );

	for (const e of f)
		// prettier-ignore
		b( 1 );
	// prettier-ignore
	[c,   d].map( fn );

	g:
	// prettier-ignore
	b( 1 );
	// prettier-ignore
	[c,   d].map( fn );

	// a body inside a body
	if (a)
		while (b)
			// prettier-ignore
			c( 1 );
	// prettier-ignore
	[c,   d].map( fn );

	// a `do`-`while` and a `return` as the body
	if (a)
		// prettier-ignore
		do  b( ); while ( c );
	// prettier-ignore
	[c,   d].map( fn );
	function h() {
		if (a)
			// prettier-ignore
			return  b;
		// prettier-ignore
		[c,   d].map( fn );
	}

	// the block spelling
	if (a)
		// prettier-ignore
		b( 1 );
	/* prettier-ignore */
	[c,   d].map( fn );

	// a blank line on either side of the directive
	if (a)
		// prettier-ignore
		b( 1 );

	// prettier-ignore
	[c,   d].map( fn );
	if (a)
		// prettier-ignore
		b( 1 );
	// prettier-ignore

	[c,   d].map( fn );

	if (a)
		// prettier-ignore
		b( 1 ); // c3

	// prettier-ignore
	[c,   d].map( fn );

	// a comment beside the directive
	if (a)
		// prettier-ignore
		b( 1 );
	// c1
	// prettier-ignore
	[c,   d].map( fn );
	if (a)
		// prettier-ignore
		b( 1 );

	// prettier-ignore
	// c2
	[c,   d].map( fn );

	// a `;` on a line of its own, and one that ends the list
	if (a)
		// prettier-ignore
		b( 1 );
	// prettier-ignore
	i( 1 );
	switch (a) {
		case 1:
			if (a)
				// prettier-ignore
				b( 1 );
			// prettier-ignore
			[c,   d].map( fn );
	}
	function j() {
		if (a)
			// prettier-ignore
			b( 1 );

		// prettier-ignore
	}

	// control: where a clause follows the body, no statement is there to take the directive, so the
	// `;` keeps its line
	if (a)
		// prettier-ignore
		b( 1 )
	// prettier-ignore
	;
	else c();

	// control: no directive below, the `;` joins the body
	if (a)
		// prettier-ignore
		b( 1 );

	[c, d].map(fn);
</script>
