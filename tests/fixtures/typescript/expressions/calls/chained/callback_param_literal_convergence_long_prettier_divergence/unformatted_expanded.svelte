<script lang="ts">
	// Two parameters, the first typed by an object literal that fits on no line of the
	// expanded chain: the chain stays flat, its arguments break out and the literal breaks
	const v1 = obj
		.a(x)
		.fn(
			(
				a: {
					b: B;
					c: C;
					d: D;
					eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee: E;
					eeeeeeeeeeeeeeeeeeee: F;
				},
				i: number
			) => {
				g(a);
			}
		);

	// The parameter's own line in the expanded chain at 100: the literal fits flat there, so
	// the chain expands
	const v2 = obj
		.a(x)
		.fn(
			(
				a: { b: B; c: C; d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD },
				i: number
			) => {
				g(a);
			}
		);

	// One wider, at 101: the chain stays flat and the literal breaks, though its own line
	// there would hold it
	const v3 = obj
		.a(x)
		.fn(
			(
				a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				},
				i: number
			) => {
				g(a);
			}
		);

	// The literal on the last parameter, whose line has no comma, at 100 and at 101
	const v4 = obj
		.a(x)
		.fn(
			(
				i: number,
				a: { b: B; c: C; d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD }
			) => {
				g(a);
			}
		);
	const v5 = obj
		.a(x)
		.fn(
			(
				i: number,
				a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				}
			) => {
				g(a);
			}
		);

	// A default value, or a comment ahead of a lone parameter
	const v6 = obj
		.a(x)
		.fn(
			(
				a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				} = y
			) => {
				g(a);
			}
		);
	const v7 = obj
		.a(x)
		.fn(
			(
				/* c */ a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				}
			) => {
				g(a);
			}
		);

	// An expression body
	const v8 = obj
		.a(x)
		.fn(
			(
				a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				},
				i: number
			) => a
		);

	// A mapped type
	const v9 = obj
		.a(x)
		.fn(
			(
				a: {
					[K in B]: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				},
				i: number
			) => {
				g(a);
			}
		);

	// The callback as the first of two arguments
	const v10 = obj
		.a(x)
		.fn(
			(
				a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				},
				i: number
			) => {
				g(a);
			},
			y
		);

	// A `function` after another argument
	const v11 = obj
		.a(x)
		.fn(
			y,
			function (
				a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				},
				i: number
			) {
				g(a);
			}
		);

	// A call argument
	g(
		obj
			.a(x)
			.fn(
				(
					a: {
						b: B;
						c: C;
						d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
					},
					i: number
				) => {
					g(a);
				}
			)
	);

	// An earlier call takes a function too: the chain expands
	const v12 = obj
		.a(() => x)
		.fn(
			(
				a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				},
				i: number
			) => {
				g(a);
			}
		);

	// A lone `function` hugs, its parameters broken
	const v13 = obj.a(x).fn(function (
		a: {
			b: B;
			c: C;
			d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
		},
		i: number
	) {
		g(a);
	});

	// Both parameters' literals too wide: both break
	const v14 = obj
		.a(x)
		.fn(
			(
				a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				},
				i: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				}
			) => {
				g(a);
			}
		);

	// Three calls: the chain stays expanded
	const v15 = obj
		.a(x)
		.b(y)
		.fn(
			(
				a: {
					b: B;
					c: C;
					d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
				},
				i: number
			) => {
				g(a);
			}
		);

	// The default value breaks in the type's place: the chain expands
	const v16 = obj
		.a(x)
		.fn(
			(
				i,
				a: { b: B } = [
					ddddddddddddddddddddddddddddddddddddddd,
					eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee
				]
			) => {
				g(a);
			}
		);
	const v17 = obj
		.a(x)
		.fn(
			(
				i,
				a: { b: B } = f(
					ddddddddddddddddddddddddddddddddddddddd,
					eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee
				)
			) => {
				g(a);
			}
		);
</script>

{obj
	.a(x)
	.fn(
		(
			a: {
				b: B;
				c: C;
				d: DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD;
			},
			i: number
		) => a
	)}
