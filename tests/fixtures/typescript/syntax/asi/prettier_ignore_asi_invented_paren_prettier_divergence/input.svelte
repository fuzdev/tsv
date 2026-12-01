<script lang="ts">
	// a frozen statement written without its `;` gets one where the next statement prints a `(`
	// its source did not have, which would otherwise call it
	async function f() {
		// prettier-ignore
		a  = x;
		(await fn1()) || fn2();

		// prettier-ignore
		fn3( a );
		(a && b) || fn2();

		// prettier-ignore
		b  = x;
		((a = 1), (b = 2));

		// prettier-ignore
		c  = x;
		(a as T) || b;

		// prettier-ignore
		d  = x;
		('str');

		// the body of a header and of a label
		if (a)
			// prettier-ignore
			fn3( a );
		(await fn1()) ? fn2() : fn3();

		lll:
		// prettier-ignore
		fn3( a );
		(a % b) * c;

		// a switch case's consequent list
		switch (a) {
			case 1:
				// prettier-ignore
				fn3( a );
				(await fn1()) ?? fn2();
		}

		// prettier-ignore
		return  a;
		(await fn1()) && fn2();
	}

	// control - any other follower leaves the statement as written
	// prettier-ignore
	e  = x
	fn3(a);
	// prettier-ignore
	g  = x
	/* c */ fn3(a);
</script>
