<script lang="ts">
	// a directive above a member of an object type in a union freezes that member alone
	type A =
		| {
				// prettier-ignore
				a:   1;
				b  :  2  ;
		  }
		| { c: 3 };
	// a later member, the object type last in the union
	type B =
		| { a: 1 }
		| {
				b  :  2  ;
				// prettier-ignore
				c:   3;
				d  :  4  ;
		  };
	// a block comment, with a blank line after the frozen member
	type C =
		| {
				/* prettier-ignore */
				a:   1;

				b  :  2  ;
		  }
		| { c: 3 };
	// each kind of member
	type D =
		| {
				// prettier-ignore
				m( a:1 ):   void;
				// prettier-ignore
				[k:string]:   1;
				// prettier-ignore
				( a:1 ):   void;
				// prettier-ignore
				new ( a:1 ):   void;
				// prettier-ignore
				get   a( ):1;
				// prettier-ignore
				readonly   c?:1;
				b  :  2  ;
		  }
		| { c: 3 };
	// the separator is frozen as written: a comma, on a line of its own, behind a comment, left out
	type E =
		| {
				// prettier-ignore
				a:   1,
				// prettier-ignore
				b:   2
				;
				// prettier-ignore
				c:   3 /* c */ ;
				// prettier-ignore
				d:   4
		  }
		| { c: 3 };
	// a member over two lines keeps its own indentation
	type F =
		| {
				// prettier-ignore
				a:   [
  1,2 ];
				b  :  2  ;
		  }
		| { c: 3 };
	// a comment after the frozen member, and one between the directive and the member
	type G =
		| {
				// prettier-ignore
				a:   1; // c
				// prettier-ignore
				// d
				b:   2;
				c  :  3  ;
		  }
		| { c: 3 };
	// a member that is itself a union of object types
	type H =
		| {
				// prettier-ignore
				a:   { b:   1 } | {c:  2};
				d  :  3  ;
		  }
		| { c: 3 };
	// an object type inside the member's object type
	type I =
		| {
				a:
					| {
							// prettier-ignore
							b:   1;
							c  :  2  ;
					  }
					| { d: 3 };
		  }
		| { c: 3 };
	// an intersection in parens
	type J =
		| (A & {
				// prettier-ignore
				a:   1;
				b  :  2  ;
		  })
		| B;
	// a union in parens, inside an intersection
	type K = A &
		(
			| {
					// prettier-ignore
					a:   1;
					b  :  2  ;
			  }
			| B
		);
	// an annotation and a type argument
	let k:
		| { a: 1 }
		| {
				// prettier-ignore
				b:   2;
				c  :  3  ;
		  };
	type L = A<
		| B
		| {
				// prettier-ignore
				a:   1;
				b  :  2  ;
		  }
	>;
	// a nullable object type, and one that is no union member
	type M = {
		// prettier-ignore
		a:   1;
		b  :  2  ;
	} | null;
	type N = A & {
		// prettier-ignore
		a:   1;
		b  :  2  ;
	};
</script>
