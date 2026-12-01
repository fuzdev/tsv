<script>
	// a directive trailing a case's last statement or an empty case freezes the case, label included
	switch (a) {
		case 1:   fn1( a ); // prettier-ignore
		case 22:  fn1( a ); break; // prettier-ignore
		case 333: {  fn1( a )  } /* prettier-ignore */
		case 4:
			fn1( a );
			fn2( a ); // prettier-ignore
		case 5:
			fn1(a);
		case   6: // prettier-ignore
		default:  fn1( a ) // prettier-ignore
	}

	// one trailing an earlier statement freezes that statement alone, and one trailing the label
	// of a case with statements is inert
	switch (a) {
		case 1:
			fn1( a ); // prettier-ignore
			fn2(a);
		case 2:
			fn1(a);
			fn2( a ); /* prettier-ignore */
			break;
		case 3: // prettier-ignore
			fn1(a);
		case 4:
	}

	// behind it, comments and a blank line
	switch (a) {
		case 1:   fn1( a ); /* c1 */ // prettier-ignore

		// c2
		case 2:   fn1( a ); // prettier-ignore
		// c3
	}
</script>
