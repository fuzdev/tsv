<script lang="ts">
	// prettier-ignore
	fn(  a  ) /* c1 */
	;

	// prettier-ignore
	const b  =  x /* c2 */
	;

	// prettier-ignore
	debugger /* c3 */
	;

	// prettier-ignore
	fn(  c  ) // c4
	;
	// an author blank INSIDE the slice is printed once, by the slice itself
	// prettier-ignore
	fn(  d  )

	// c5
	;
	fn1();

	// prettier-ignore
	fn(  e  )

	/* c6 */;
	fn2();

	// a blank below the slice is kept, in a `case` too
	// prettier-ignore
	fn(  f  ) // c7
	;

	fn3();
	switch (a) {
		case 1:
			// prettier-ignore
			fn(  g  ) // c8
			;

			fn4();
	}

	// a blank between a `//` and the `;` below it is inside the slice too
	// prettier-ignore
	fn(  h  ) // c9

	;
	fn5();
	switch (a) {
		case 1:
			// prettier-ignore
			fn(  i  ) // c10

			;
			// c11
			;
			fn6();
	}

	// the same below a header the directive leaves formatted
	if (a)
		// prettier-ignore
		fn(  j  ) // c12

;
	fn7();
	switch (a) {
		case 1:
			if (b)
				// prettier-ignore
				fn(  k  ) // c13

;
			fn8();
	}
</script>
