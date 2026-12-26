<script lang="ts">
	// a comment attached to a wrapper makes the call no test call: its arguments break out
	it(
		'text',
		// c
		fakeAsync(() => {
			a();
		})
	);
	it(
		'text',
		fakeAsync(() => {
			a();
		}) /* c */
	);
	beforeEach(
		/* c */ fakeAsync(() => {
			a();
		})
	);
	beforeEach(
		fakeAsync(() => {
			a();
		}) // c
	);

	// a comment inside the wrapper is attached to the wrapper's own argument, so the test call
	// stays flat and the wrapper breaks its arguments out
	it(
		'text',
		fakeAsync(
			/* c */ () => {
				a();
			}
		)
	);
	it(
		'text',
		inject(
			[A],
			/* c */ (a) => {
				a();
			}
		)
	);
	it(
		'text',
		fakeAsync(
			() => {
				a();
			} // c
		)
	);
	beforeEach(
		fakeAsync(
			// c
			() => {
				a();
			}
		)
	);

	// a directive alone on its line there freezes the callback
	it(
		'text',
		fakeAsync(
			// prettier-ignore
			() => { a(  b  ); }
		)
	);

	// a comment in the callback's empty parameter list, or directly before its `=>`, is the
	// callback's own, so past the width the wrapper breaks its arguments out too
	it(
		'does something long enough to overflow the print width when it is combined with the rest',
		fakeAsync((/* c */) => {
			a();
		})
	);
	it(
		'does something long enough to overflow the print width when it is combined with the rest',
		fakeAsync(async () /* c */ => {
			a();
		})
	);

	it(
		'does something long enough to overflow the print width when it is combined with the rest',
		fakeAsync(function (/* c */) {
			a();
		})
	);
	it('does something long enough to overflow the print width when it is combined with the rest', function (/* c */) {
		a();
	});

	// one in a wrapper's empty argument list is attached to the wrapper, so the call breaks its
	// arguments out
	it('text', inject(
		// c
	));
	it('does something long enough to overflow the print width when it is combined with the rest', fakeAsync(
		/* c */
	));
	beforeEach(fakeAsync(
		// c
	));

	// one between the wrapper's name and its `(` is the name's, and changes nothing
	it(
		'does something long enough to overflow the print width when it is combined with the rest',
		fakeAsync /* c1
		 * c2 */ ()
	);
	it('does something long enough to overflow the print width when it is combined with the rest', fakeAsync /* c */ (
		/* d */
	));
	beforeEach(
		fakeAsync /*
		 * c
		 */ ()
	);

	// one on a parameter is that parameter's, so the wrapper keeps the callback on its line and
	// only the parameter list breaks
	it(
		'does something long enough to overflow the print width when it is combined with the rest',
		fakeAsync((/* c */ a) => {
			a();
		})
	);

	// a `function`'s parameter is the same, and a comment past the `)` is its body's
	it(
		'does something long enough to overflow the print width when it is combined with the rest',
		function (/* c */ done) {
			a();
		}
	);
	it(
		'does something long enough to overflow the print width when it is combined with the rest',
		function () /* c */ {
			a();
		}
	);

	// a comment in the callback's body, or past the whole call, changes nothing
	afterEach(
		async(() => {
			// c
		})
	);
	it(
		'text',
		async(() => {
			a();
		})
	); // c
</script>
