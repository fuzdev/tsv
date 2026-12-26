<script lang="ts">
	// a test call's callback can sit inside an Angular wrapper: the wrapper stays on the name's
	// line and the callback's body hangs from it
	it(
		'text',

		async(() => {
			a();
		})
	);
	it(
		'text',

		inject((a, b) => {
			a();
		})
	);
	it(
		'text',

		fakeAsync(function () {
			a();
		})
	);
	it(
		'text',

		waitForAsync(async () => {
			a();
		})
	);
	it(
		'text',

		fakeAsync(() => {})
	);

	// other test callees, a member one included, and a template name
	describe(
		'text',

		fakeAsync(() => {
			a();
		})
	);
	it.only(
		'text',

		fakeAsync(() => {
			a();
		})
	);
	test.describe.skip(
		`text ${a}`,

		fakeAsync(() => {
			a();
		})
	);

	// a name past the print width still does not wrap
	it(
		'does something really long and complicated so I have to write a very long name for the test',

		fakeAsync(() => {
			a();
		})
	);

	// a setup call whose only argument is a wrapper
	beforeEach(
		async(() => {
			a();
		})
	);
	beforeAll(
		inject((a, b) => {
			a();
		})
	);
	afterEach(
		fakeAsync(() => {
			a();
		})
	);
	afterAll(
		waitForAsync(() => {
			a();
		})
	);

	// inside another test call
	describe('text', () => {
		beforeEach(
			waitForAsync(() => {
				a();
			})
		);

		it(
			'text',

			waitForAsync(() => {
				a();
			})
		);
	});

	// a wrapper taking its dependencies ahead of the callback
	it(
		'text',

		inject([A], (a) => {
			a();
		})
	);
	beforeEach(
		inject([A, B], (a, b) => {
			a();
		})
	);

	// options after the callback make it an ordinary call too
	it(
		'text',

		fakeAsync(
			() => {
				a();
			},
			{ flush: false }
		)
	);

	// a timeout, with any callback in the wrapper
	it(
		'text',

		fakeAsync(() => {
			a();
		}),
		2500
	);
	it(
		'text',

		fakeAsync((a, b) => fn(a, b)),
		2500
	);

	// type arguments ride the head
	beforeEach<T>(
		fakeAsync<U>(() => {
			a();
		})
	);

	// a default parameter written over several lines opens the wrapper callback's own list
	it(
		'text',

		fakeAsync(
			(
				a = {
					b: 1
				}
			) => {
				a();
			}
		)
	);

	// a wrapper inside a wrapper is an ordinary argument
	it(
		'text',

		async(
			inject((a) => {
				a();
			})
		)
	);
	beforeEach(
		async(
			inject([A], (a) => {
				a();
			})
		)
	);

	// control: any other call around the callback breaks the arguments out
	it(
		'text',
		fn(() => {
			a();
		})
	);
	beforeEach(
		fn(() => {
			a();
		})
	);
	it(
		'text',
		a.fakeAsync(() => {
			a();
		})
	);

	// control: a name that is no string, a test callee with the wrapper alone, a setup call given a
	// name
	it(
		name,
		fakeAsync(() => {
			a();
		})
	);
	it(
		fakeAsync(() => {
			a();
		})
	);
	beforeEach(
		'text',
		fakeAsync(() => {
			a();
		})
	);

	// control: a wrapper outside a test call
	fn(
		fakeAsync(() => {
			a();
		})
	);
	fn(
		'text',
		fakeAsync(() => {
			a();
		})
	);
	fakeAsync(() => {
		a();
	});

	// control: a setup call taking more than the wrapper, or named by a member
	beforeEach(
		fakeAsync(() => {
			a();
		}),
		2500
	);
	test.beforeEach(
		fakeAsync(() => {
			a();
		})
	);

	// control: an optional call anywhere
	it?.(
		'text',
		fakeAsync(() => {
			a();
		})
	);
	beforeEach?.(
		fakeAsync(() => {
			a();
		})
	);
	it(
		'text',
		fakeAsync?.(() => {
			a();
		})
	);

	// control: a third argument that is not a number
	it(
		'text',
		fakeAsync(() => {
			a();
		}),
		opts
	);
</script>
