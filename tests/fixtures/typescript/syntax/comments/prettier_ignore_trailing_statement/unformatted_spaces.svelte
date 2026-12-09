<script lang="ts">
	// a directive trailing a statement's line freezes that statement, and only that one
	fn1(  a,  b  )  ;
	const a = {
		x:  1,   y:  2
	};   // prettier-ignore
	fn2(  a,  b  )  ;
	fn3( a,  b );   // prettier-ignore

	// the block spelling
	const c = [1,   2];   /* prettier-ignore */
	fn4(  a,  b  )  ;

	// other comments on the statement's line
	fn5( a,  b ); /* c1 */ // prettier-ignore
	fn6( a,  b );   /* prettier-ignore */ // c2
	fn7( a,  b ); /* c3
	c4 */ // prettier-ignore
	fn14( a,  b );   /* prettier-ignore */   /* c10 */
	fn15( a,  b );   /** c11 */   /* prettier-ignore */

	// a block merged into the directive leaves no directive
	fn16(  a,  b  );   /* prettier-ignore
	 *//** c12
	 */

	// behind an empty case, the same
	switch  (  a  )  {
		case   7  :   /* prettier-ignore
		 *//** c13
		 */
		default  :
			fn17(  a  );
	}

	// two statements on one line - the directive follows the second
	fn8(  a,  b  )  ;
	fn9( a,  b );   // prettier-ignore

	// comments inside the frozen statement, and one glued before it
	/* c5 */ fn10( /* c6 */ a /* c7 */ );   // prettier-ignore
	const d  = ( // c8
		a  + b /* c9 */
	);   // prettier-ignore

	// an own-line directive above the same statement
	// prettier-ignore
	fn11( a,  b );   // prettier-ignore

	// a multi-line value keeps its lines as written
	const e  = `
  ${ a }
`;   // prettier-ignore
	const f  = cond ? { x,  y } // prettier-ignore
	: { y,  x };   // prettier-ignore

	// an author blank after the directive is kept
	fn12( a,  b );   // prettier-ignore

	fn13(  a,  b  )  ;
</script>
