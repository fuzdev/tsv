<script lang="ts">
	// a `;` ahead of a statement prints nothing, so a directive above it freezes that statement
	// prettier-ignore
	;
	[a,   b].forEach(fn);

	fn(a);
	// prettier-ignore
	;
	[a,   b].forEach(fn);
	fn(b);

	// a frozen slice keeps the parentheses the `;` guards
	fn(a);
	// prettier-ignore
	;
	(new  A).b();

	// the block spelling
	fn(a);
	/* prettier-ignore */
	;
	[a,   b].forEach(fn);

	// any statement kind
	fn(a);
	// prettier-ignore
	;
	`a${  b  }`.c(  );
	fn(a);
	// prettier-ignore
	;
	const c  =  [1,   2];
	fn(a);
	// prettier-ignore
	;
	if (a)  { b(  ) }
	fn(a);
	// prettier-ignore
	;
	function  g( )  { }
	fn(a);
	// prettier-ignore
	;
	type  T  =  A

	// a statement above that takes no `;`
	class C {}
	// prettier-ignore
	;
	(new  A).b();

	// a blank line above the directive, and one below it
	fn(a);

	// prettier-ignore
	;
	[a,   b].forEach(fn);
	fn(a);
	// prettier-ignore

	;
	[a,   b].forEach(fn);

	// a comment on either side of the `;`
	fn(a);
	// prettier-ignore
	// c1
	;
	[a,   b].forEach(fn);
	fn(a);
	// prettier-ignore
	;
	/* c2 */ [a,   b].forEach(fn);

	// two `;`s, the comment between them
	fn(a);
	// prettier-ignore
	;
	// c4
	;
	[a,   b].forEach(fn)
	switch (a) {
		case 1:
			fn(a);
			// prettier-ignore
			;
			// c4
			;
			[a,   b].forEach(fn)
	}

	// control: with a directive on each side of the `;`, the one below it is enough
	fn(a);
	// prettier-ignore
	;
	// prettier-ignore
	[a,   b].forEach(fn);

	// only the next statement is frozen
	fn(a);
	// prettier-ignore
	;
	[a,   b].forEach(fn);
	;
	[a,   b].forEach(fn);

	// one after another
	// prettier-ignore
	;
	[a,   b].forEach(fn);
	// prettier-ignore
	;
	(new  A).b();

	// the same where the next `;` ends the frozen statement too
	fn(a);

	// prettier-ignore
	;
	[a,   b].forEach(fn)

	// prettier-ignore
	;
	(new  A).b()

	// prettier-ignore
	;
	[b,   c].forEach(fn)
	switch (a) {
		case 1:
			// prettier-ignore
			;
			[a,   b].forEach(fn)
			// prettier-ignore
			;
			(new  A).b()
	}

	// the same with a comment behind that `;`, and a blank above the directive
	// prettier-ignore
	;
	[a,   b].forEach(fn)

	// prettier-ignore
	;
	// c5
	(new  A).b();
	switch (a) {
		case 1:
			// prettier-ignore
			;
			[a,   b].forEach(fn)

			// prettier-ignore
			;
			// c5
			(new  A).b();
	}

	// every statement list
	function f1() { ; // prettier-ignore
		[a,   b].forEach(fn);
	}
	const f2 = () => {
		fn(a);
		// prettier-ignore
		;
		[
			a,   b
		].forEach(fn);
	};
	class D {
		static {
			; // prettier-ignore
			[a,   b].forEach(fn);
		}
	}
	namespace N {
		fn(a);
		// prettier-ignore
		;
		[a,   b].forEach(fn);
	}
	switch (a) {
		case 1:
			// prettier-ignore
			;
			[a,   b].forEach(fn);
		case 2:
			fn(a);

			// prettier-ignore
			;
			(new  A).b();
			fn(  b  );
		case 3:
			// control: trailing, it freezes the statement above alone
			fn(  a  );
			; // prettier-ignore
			[a,   b].forEach(fn);
	}

	// a string where no directive prologue is open, or in its own parentheses
	fn(a);
	// prettier-ignore
	;
	'use   strict';
	{
		// prettier-ignore
		;
		'use   strict';
	}
	class F {
		static {
			// prettier-ignore
			;
			"use   strict";
		}
	}
	function f4() {
		// prettier-ignore
		;
		(  'use   strict'  );
	}

	// one statement ahead closes the prologue, and no other block has one
	function f5() {
		fn(a);
		// prettier-ignore
		;
		'use   strict'
	}
	function f6() {
		if (a) b();
		// prettier-ignore
		;
		'use   strict'
	}
	for (;;) {
		// prettier-ignore
		;
		'use   strict'
	}
	do {
		// prettier-ignore
		;
		'use   strict'
	} while (a);
	while (a) {
		// prettier-ignore
		;
		'use   strict'
	}
	try {
		b();
	} catch {
		// prettier-ignore
		;
		'use   strict'
	}

	// control: a directive trailing the statement above freezes that one alone
	fn(  a  );
	; // prettier-ignore
	[a,   b].forEach(fn);

	// control: a plain comment there freezes nothing
	fn(a);
	// c3
	;
	[a,   b].forEach(fn);

	// control: with no statement after the `;` the directive stays where it is
	function f3() {
		fn(a);
		// prettier-ignore
		;
	}

	// control: a `;` that is a statement's body prints, and a directive before it reaches no further
	while (fn(a))
		// prettier-ignore
		;
	fn(  b  );

	// control: in a class body the directive freezes the member after the `;`
	class E {
		a = 1;
		// prettier-ignore
		;
		b  =  2;
	}
</script>
