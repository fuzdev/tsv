<script lang="ts">
	// A block-terminal curried chain hugged as the last of several arguments keeps every head on
	// the callee's line, whatever its heads are: the hug prints the chain without its own layout
	// (prettier's expandLastArg), so a destructured, default, rest or generic head, or a return
	// type with parameters, does not break it after the first `=>`
	fn('a', ({ a }) =>
		async (b) => {
			go();
		});
	fn('a', (a = 1) =>
		(b) => {
			go();
		});
	fn('a', (...a) =>
		(b) => {
			go();
		});
	fn('a', <T extends A>(a: T) =>
		(b) => {
			go();
		});
	fn('a', (a): R =>
		(b) => {
			go();
		});

	// the trigger on an inner head, and a longer chain
	fn('a', (a) =>
		async ({ b }) => {
			go();
		});
	fn('a', (a) =>
		async (b): Promise<void> => {
			go();
		});
	fn('a', ({ a }) =>
		(b) =>
		(c) => {
			go();
		});
	fn('a', (a) =>
		({ b }) =>
		(c) => {
			go();
		});

	// the same hug under `new`, a curried callee, and at value positions
	new A('a', ({ a }) =>
		async (b) => {
			go();
		});
	fn(1)(
		'a',
		({ a }) =>
			async (b) => {
				go();
			}
	);
	const x = fn('a', ({ a }) =>
		async (b) => {
			go();
		});
	y = {
		k: fn('a', ({ a }) =>
			async (b) => {
				go();
			})
	};
	fn(
		g('a', ({ a }) =>
			async (b) => {
				go();
			})
	);
	function f() {
		return fn('a', ({ a }) =>
			async (b) => {
				go();
			});
	}

	// a chain nested in the hugged body takes its own layout: the hug's printing stops at the body
	fn('a', ({ a }) =>
		async (b) => {
			return g(
				(x = 1) =>
					(y) =>
						z
			);
		});
	fn('a', ({ a }) =>
		async (b) => {
			return (x = 1) =>
				(y) =>
					z;
		});
	fn(({ a }) => async (b) => {
		return (x = 1) => (y) => z;
	});

	// block comments between the heads ride along
	fn('a', ({ a }) =>
		/* c */ async (b) => {
			go();
		});
	fn('a', ({ a }) =>
		async (b) => /* c */ {
			go();
		});
	fn('a', ({ a } /* c */) =>
		async (b) => {
			go();
		});

	// controls: a plain-head chain hugs, the sole argument hugs, and the first argument breaks out
	fn('a', (a) => async (b) => {
		go();
	});
	fn(({ a }) => async (b) => {
		go();
	});
	new A(({ a }) => async (b) => {
		go();
	});
	fn(
		({ a }) =>
			async (b) => {
				go();
			},
		1
	);

	// a return type that will break refuses the hug: the argument breaks out, and there the chain
	// takes its own layout, its heads on lines of their own
	fn(
		(
			a
		): {
			b: 1;
		} => (c) => {
			go();
		}
	);
	new A(
		(
			a
		): {
			b: 1;
		} => (c) => {
			go();
		}
	);

	// so does a leading comment on the argument, under `new` as under a plain callee
	new A(
		/* c */ ({ a }) => async (b) => {
			go();
		}
	);
	fn(
		/* c */ ({ a }) =>
			async (b) => {
				go();
			}
	);

	// controls: a non-block terminal is no hug, so the heads break as the chain layout says
	fn(
		'a',
		({ a }) =>
			(b) =>
				b
	);
	fn('a', ({ a }) => (b) => ({ c: b }));
</script>
