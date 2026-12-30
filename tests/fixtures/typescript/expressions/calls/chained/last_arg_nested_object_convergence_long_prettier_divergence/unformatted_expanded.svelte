<script lang="ts">
	// The object is the last of two arguments: it fits on no line of the expanded chain, so
	// the chain stays flat and the object breaks
	const a1 = expr
		.fn1()
		.fn2(b, {
			prop1: 'value1value1value1value1',
			prop2: 'value2value2value2value2',
			prop3: 'value3value3'
		});

	// The call's line in the expanded chain at 100: the object fits flat there, so the chain
	// expands
	const a2 = expr
		.fn1()
		.fn2(b, { prop1: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' });

	// One wider, at 101: the chain stays flat
	const a3 = expr
		.fn1()
		.fn2(b, {
			prop1: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
		});

	// Under a cast
	const a4 = expr
		.fn1()
		.fn2({
			prop1: 'value1value1value1value1',
			prop2: 'value2value2value2value2',
			prop3: 'value3value3'
		} as A);
	const a5 = expr
		.fn1()
		.fn2(<A>{
			prop1: 'value1value1value1value1',
			prop2: 'value2value2value2value2',
			prop3: 'value3value3'
		});
	const a6 = expr
		.fn1()
		.fn2({
			prop1: 'value1value1value1value1',
			prop2: 'value2value2value2value2',
			prop3: 'value3value3'
		} satisfies A);
	const a7 = expr
		.fn1()
		.fn2(b, {
			prop1: 'value1value1value1value1',
			prop2: 'value2value2value2value2',
			prop3: 'value3value3'
		} as A);

	// The body of an arrow that is the last of two arguments
	const a8 = expr
		.fn1()
		.fn2(b, (c) => ({
			prop1: 'value1value1value1value1',
			prop2: 'value2value2value2value2',
			prop3: 'value3value3'
		}));
	const a9 = expr
		.fn1()
		.fn2(b, async (c, d) => ({
			prop1: 'value1value1value1value1',
			prop2: 'value2value2value2value2',
			prop3: 'value3value3'
		}));

	// The last argument of a call that is the sole argument: that call takes a line of its own
	const a10 = expr
		.fn1()
		.fn2(
			fn3(b, {
				prop1: 'value1value1value1value1',
				prop2: 'value2value2value2value2',
				prop3: 'value3value3'
			})
		);

	// That line in the expanded chain at 100, then at 101
	const a11 = expr
		.fn1()
		.fn2(
			fn3(b, { prop1: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' })
		);
	const a12 = expr
		.fn1()
		.fn2(
			fn3(b, {
				prop1: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
			})
		);

	// The same with a `new` expression
	const a13 = expr
		.fn1()
		.fn2(
			new A(b, {
				prop1: 'value1value1value1value1',
				prop2: 'value2value2value2value2',
				prop3: 'value3value3'
			})
		);

	// The last argument of a call that is an arrow's body
	const a14 = expr
		.fn1(b)
		.fn2((c) =>
			fn3(c, {
				prop1: 'value1value1value1value1',
				prop2: 'value2value2value2value2',
				prop3: 'value3value3'
			})
		);

	// Three calls
	const a15 = expr
		.fn1()
		.fn2(b)
		.fn3(c, {
			prop1: 'value1value1value1value1',
			prop2: 'value2value2value2value2',
			prop3: 'value3value3'
		});

	// A call argument, and a property value
	fn4(
		expr
			.fn1()
			.fn2(b, {
				prop1: 'value1value1value1value1',
				prop2: 'value2value2value2value2',
				prop3: 'value3value3'
			})
	);
	const a16 = {
		prop: expr
			.fn1()
			.fn2(b, {
				prop1: 'value1value1value1value1',
				prop2: 'value2value2value2value2',
				prop3: 'value3value3'
			})
	};

	// An earlier call takes a function: the chain expands
	const a17 = expr
		.fn1((c) => c)
		.fn2(b, {
			prop1: 'value1value1value1value1',
			prop2: 'value2value2value2value2',
			prop3: 'value3value3'
		});

	// The arguments ahead of the object leave its line no room to hug: they break out, the object
	// stays flat on a line of its own, and the chain expands
	const a18 = expr
		.fn1()
		.fn2(
			fn3(
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
				cccccccccccccccccccc,
				{ a: 1 }
			)
		);
	const a19 = expr
		.fn1()
		.fn2(
			new A(
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
				cccccccccccccccccccc,
				{ a: 1 }
			)
		);
	const a20 = expr
		.fn1()
		.fn2(() =>
			fn3(
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
				cccccccccccccccccccc,
				{ a: 1 }
			)
		);

	// The cast's type breaks in the object's place: the chain expands
	const a21 = expr
		.fn1()
		.fn2({ a: 1 } as Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa<
			Bbbbbbbbbbbbbbbbbbbbbbbbbbbb,
			Cccccccccccccccccccccccccccccccc
		>);
	const a22 = expr
		.fn1()
		.fn2(<
			Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa<
				Bbbbbbbbbbbbbbbbbbbbbbbbbbbb,
				Cccccccccccccccccccccccccccccccc
			>
		>{ a: 1 });
	const a23 = expr
		.fn1()
		.fn2(b, { a: 1 } as Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa<
			Bbbbbbbbbbbbbbbbbbbbbbbbbbbb,
			Cccccccccccccccccccccccccccccccc
		>);

	// An object that does not hug, behind another object or under a `!`: it fits on a line of its
	// own, and the chain expands
	const a24 = expr
		.fn1()
		.fn2(
			{ a: 1 },
			{ prop1: 'value1value1value1value1', prop2: 'value2value2value2value2', prop3: 'value3' }
		);
	const a25 = expr
		.fn1()
		.fn2(
			b,
			{ prop1: 'value1value1value1value1', prop2: 'value2value2value2value2', prop3: 'value3' }!
		);

	// A line comment behind the object breaks the arguments out, and the object stays flat
	const a26 = expr.fn1().fn2(
		b,
		{ prop1: 'value1value1value1value1', prop2: 'value2value2value2value2', prop3: 'value3value3' } // c
	);

	// A block comment behind the object keeps it from hugging too
	const a27 = expr
		.fn1()
		.fn2(
			bbbbbbbbbbbbbbbbbb,
			{ prop1: 'value1value1value1value1', prop2: 'value2value2value2' } /* c */
		);
</script>

{expr
	.fn1()
	.fn2(b, {
		prop1: 'value1value1value1value1',
		prop2: 'value2value2value2value2',
		prop3: 'value3value3'
	})}
