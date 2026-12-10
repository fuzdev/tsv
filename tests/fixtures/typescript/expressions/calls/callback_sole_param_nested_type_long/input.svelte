<script lang="ts">
	// A block-bodied callback after a preceding argument, whose sole parameter's object type holds a
	// nested object type and fits on no line flat: every argument breaks out, and the object type
	// breaks for width inside the broken-out argument
	fn(
		lead,
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// a lone argument
	fn(
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// the first argument
	reduce(
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			return 1;
		},
		''
	);

	// new
	new Xy(
		lead,
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// a member callee
	obj.a.fn(
		lead,
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// a two-call member chain
	obj
		.a()
		.fn(
			lead,
			(a: {
				b: { c: C; e: E };
				d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
			}) => {
				g(a);
			}
		);

	// an initializer
	const v = fn(
		lead,
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// under `await`
	await fn(
		lead,
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// a returned call
	function f() {
		return fn(
			lead,
			(a: {
				b: { c: C; e: E };
				d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
			}) => {
				g(a);
			}
		);
	}

	// an argument of an argument
	wrap(
		fn(
			lead,
			(a: {
				b: { c: C; e: E };
				d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
			}) => {
				g(a);
			}
		)
	);

	// a sole destructured parameter
	fn(
		lead,
		({
			b
		}: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(b);
		}
	);

	// an async arrow
	fn(
		lead,
		async (a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// a function callback
	fn(
		lead,
		function (a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) {
			g(a);
		}
	);

	// a nested array of an object type
	fn(
		lead,
		(a: {
			b: { c: C }[];
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// a nested reference holding an object type
	fn(
		lead,
		(a: {
			b: Record<K, { c: C }>;
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// a nested mapped type
	fn(
		lead,
		(a: {
			b: { [K in X]: C };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// an object type annotating a nested function type's parameter
	fn(
		lead,
		(a: {
			b: (x: { c: C }) => void;
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// At 100 the broken-out argument line holds the flat object type, so it stays flat there
	fn(
		lead,
		(a: { b: { c: C; e: E }; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) => {
			g(a);
		}
	);

	// At 101 it does not, so the object type breaks
	fn(
		lead,
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// A `function` callback with an object return type ends the broken-out argument line at that
	// type's `{`: at 100 that line holds the flat object type
	fn(
		lead,
		function (a: { b: { c: C; e: E }; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }): {
			x: X;
		} {
			g(a);
		}
	);

	// At 101 it does not, so the parameter's object type breaks
	fn(
		lead,
		function (a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}): { x: X } {
			g(a);
		}
	);

	// a `function` callback after a preceding argument in a two-call member chain
	obj
		.a()
		.fn(
			lead,
			function (a: {
				b: { c: C; e: E };
				d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
			}) {
				g(a);
			}
		);

	// an arrow as the first argument of `new`
	new Xy(
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		},
		''
	);

	// Where the whole hug fits flat on the call's line it prints flat, however the object type was
	// written: at 100
	fn(lead, (a: { b: { c: C; e: E }; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) => {
		g(a);
	});

	// a lone argument of a two-call member chain
	obj
		.a()
		.fn(
			(a: {
				b: { c: C; e: E };
				d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
			}) => {
				g(a);
			}
		);

	// a `function` callback with an object return type after a preceding argument in a two-call
	// member chain
	obj
		.a()
		.fn(
			lead,
			function (a: {
				b: { c: C; e: E };
				d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
			}): { x: X } {
				g(a);
			}
		);

	// control: a `function` first argument keeps its parameters breakable, so it hugs in both
	// formatters, its object type broken inside the hug
	reduce(function (a: {
		b: { c: C; e: E };
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	}, '');

	// control: so does one under `new`, written expanded
	new Xy(lead, function (a: {
		b: { c: C; e: E };
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	});

	// control: written flat, one under `new` whose flat object type does not fit on the broken-out
	// argument line hugs in both formatters, its object type broken inside the hug
	new Fn(lead, function (a: {
		b: { c: C; e: E };
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	});

	// control: a blank line between the object type's members breaks the signature, so every
	// argument breaks out in both formatters
	fn(
		lead,
		(a: {
			b: { c: C; e: E };

			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// control: a lone `function` callback hugs in both formatters, its object type broken inside the
	// hug
	fn(function (a: {
		b: { c: C; e: E };
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	});

	// As the first argument the broken-out line ends at its comma: at 101 it does not hold the flat
	// object type, so every argument breaks out
	reduce(
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {},
		''
	);

	// A `function` callback with an object return type whose flat hug fits on the call's line up to
	// that type's `{`: the return type breaks there instead
	fn(lead, function (a: { b: { c: C; e: E }; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }): {
		x: X;
	} {
		return g(a);
	});

	// In a member chain the broken-out argument sits in the expanded chain: at 100 the nested type's
	// member line fits there, so the chain expands and every argument breaks out
	obj
		.a()
		.fn(
			(a: {
				b: { c: C; e: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE };
				d: E;
			}) => {
				g(a);
			}
		);

	// At 100 the nested type's member line fits on the broken-out argument, so every argument breaks
	// out with it flat
	fn(
		(a: {
			b: { c: C; e: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE };
			d: E;
		}) => {
			g(a);
		}
	);

	// Only a member holding the nested type is measured there: a member without one that overflows
	// the broken-out argument has nothing to break, so every argument breaks out
	fn(
		(a: {
			b: { c: C };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// A member chain that expands on its own cannot go back flat, so where the broken-out argument
	// breaks the nested type, both formatters break it there
	obj
		.a()
		.b()
		.fn(
			(a: {
				b: {
					c: C;
					e: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
				};
				d: E;
			}) => {
				g(a);
			}
		);

	// Where the hug would break the nested type too, its member line overflowing there, both
	// formatters break every argument out with it broken
	fn(
		(a: {
			b: {
				c: C;
				e: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
			};
			d: E;
		}) => {
			g(a);
		}
	);
</script>

<!-- a template expression -->
<p>
	{fn(
		lead,
		(a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	)}
</p>
