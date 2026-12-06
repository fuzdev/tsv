<script lang="ts">
	// a kind that always ends in `;` gets one
	const a = [1,   2]; // prettier-ignore
	let b = { x:  1 }; /* prettier-ignore */
	for (;;) {
		break; // prettier-ignore
	}

	// an expression statement, `return` or `throw` written without one stays without one
	c  = [1,   2]; // prettier-ignore
	fn1( a ); // prettier-ignore
	function f() {
		return  a; // prettier-ignore
	}
	if (cond)  fn2( a ); // prettier-ignore
	do {  fn3( a )  } while ( cond ); // prettier-ignore
	type T  = 1 | 2 // prettier-ignore

	// a `;` on the next line belongs to the statement the directive trails
	d  = [1,   2]; // prettier-ignore
	[a].map(fn);
	const e  = [1,   2]; // prettier-ignore
	(a || b).c();
	g  = [1,   2]; /* c1 */ // prettier-ignore
	[a].map(fn);
	h  = [1,   2]; // prettier-ignore
	m  = x; /* prettier-ignore */
	fn4( a ); // prettier-ignore
	fn5(a);
</script>
