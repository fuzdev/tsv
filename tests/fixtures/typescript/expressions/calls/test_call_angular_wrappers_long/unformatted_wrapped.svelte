<script lang="ts">
	// the parameters of a wrapper's callback break on width - 100 stays flat
	it(
		'text',
		inject((aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
			a();
		})
	);

	// 101 - the list breaks, one parameter per line
	it(
		'text',
		inject((aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
			a();
		})
	);

	// a setup call, the same - 100 stays flat
	beforeEach(
		inject((aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
			a();
		})
	);

	// 101 - the list breaks
	beforeEach(
		inject((aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
			a();
		})
	);

	// type parameters take the same rule - 100 stays flat
	it(
		'text',
		fakeAsync(<TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT, U>() => {
			a();
		})
	);

	// 101 - the type-parameter list breaks
	it(
		'text',
		fakeAsync(<TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT, U>() => {
			a();
		})
	);

	// a single destructured parameter hugs - 100 stays flat
	it(
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
		inject(({ a, b }) => {
			a();
		})
	);

	// 101 - the object breaks and the list does not
	it(
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
		inject(({ a, b }) => {
			a();
		})
	);

	// with no parameters there is nothing to break - 101 stays on one line
	it(
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
		fakeAsync(() => {
			a();
		})
	);

	// a function expression, the same
	it(
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
		fakeAsync(function () {
			a();
		})
	);

	// an expression body - 100 stays flat
	it(
		'text',
		fakeAsync(() => fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa))
	);

	// 101 - the body moves below the arrow
	it(
		'text',
		fakeAsync(() => fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa))
	);

	// a setup call's, the same - 100 stays flat
	beforeEach(fakeAsync(() => fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)));

	// 101 - the body moves below the arrow
	beforeEach(
		fakeAsync(() => fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa))
	);

	// a wrapper with two arguments is an ordinary call - 100 hugs the callback
	it(
		'text',
		inject([aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa], (a) => {
			a();
		})
	);

	// 101 - every argument of the wrapper breaks out, the name's line does not
	it(
		'text',
		inject([aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa], (a) => {
			a();
		})
	);

	// a setup call's, the same - 100 hugs the callback
	beforeEach(
		inject([aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa], (a) => {
			a();
		})
	);

	// 101 - every argument of the wrapper breaks out
	beforeEach(
		inject([aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa], (a) => {
			a();
		})
	);

	// a callback ahead of the wrapper's options breaks its parameters too - 100 stays flat
	it(
		'text',
		fakeAsync((aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
			a();
		}, { flush: false })
	);

	// 101 - the list breaks
	it(
		'text',
		fakeAsync((aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
			a();
		}, { flush: false })
	);

	// so is a wrapper whose argument is no function - 100 stays flat
	it('text', fakeAsync(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa));

	// 101 - the wrapper's argument breaks out
	it(
		'text',
		fakeAsync(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
	);

	// a setup call's, the same - 100 stays flat
	beforeEach(fakeAsync(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa));

	// 101 - the wrapper's argument breaks out
	beforeEach(
		fakeAsync(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
	);

	// a wrapper with no argument has nothing to break - 101 stays on one line
	it(
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
		fakeAsync()
	);

	// an ordinary call in the callback's body keeps its own layout - 101 breaks its arguments out
	it(
		'text',
		fakeAsync(() => {
			fn(
				(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
					a();
				}
			);
		})
	);

	// control: a wrapper outside a test call - 100 hugs the callback
	fakeAsync((aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
		a();
	});

	// 101 - the argument breaks out, not the parameter list
	fakeAsync(
		(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
			a();
		}
	);

	// control: a wrapper in a call that is no test call - 100 hugs the callback
	it(
		'text',
		fakeAsync((aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
			a();
		}),
		opts
	);

	// 101 - the argument breaks out
	it(
		'text',
		fakeAsync(
			(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
				a();
			}
		),
		opts
	);

	// control: a setup call taking the callback itself - 100 hugs it
	beforeEach((aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
		a();
	});

	// 101 - the argument breaks out
	beforeEach(
		(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: A, b: B) => {
			a();
		}
	);
</script>
