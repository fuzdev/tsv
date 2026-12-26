<script lang="ts">
	// a directive sharing its line with a `;` that prints nothing takes a line of its own and
	// freezes the statement after it - the block spelling, ahead of the `;`
	/* prettier-ignore */ ;
	[a,   b].forEach(fn);

	fn(a);
	/* prettier-ignore */ ;
	(new  A).b();

	function f() {
		/* prettier-ignore */ ;
		[a,   b].forEach(fn);
	}

	// behind the `;`, below a comment on a line of its own
	fn(a);
	// c1
	; // prettier-ignore
	[a,   b].forEach(fn);

	// behind a `//` that ends the line of the statement above
	fn(a); // c2
	; // prettier-ignore
	[a,   b].forEach(fn);

	// below a run of comments, whose own line it does not share
	fn(a);
	/* c3 */ /* c4 */
	/* prettier-ignore */ ;
	[a,   b].forEach(fn);

	// first after a `case` label, behind the `;`
	switch (a) {
		case 1:
			; // prettier-ignore
			[a,   b].forEach(fn);
	}

	// a comment ahead of a `;` of its own keeps its line, and the directive below keeps its own
	fn(a)
	/* c5 */ ;
	// prettier-ignore
	;
	[a,   b].forEach(fn);
	switch (a) {
		case 1:
			fn(a)
			/* c5 */ ;
			// prettier-ignore
			;
			[a,   b].forEach(fn);
	}

	// control: a comment that keeps the directive's line leaves it inert
	fn(a);
	/* c6 */ /* prettier-ignore */ ;
	[a,   b].forEach(fn);
	fn(a);
	/* prettier-ignore */ /* c7 */ ;
	[a,   b].forEach(fn);
</script>
