<script lang="ts">
	// The pair ahead of an arrow function's block body, where tsc's parser throws on the line
	// without it
	// A lone parameter the printer pairs behind a keyword, and a pair it adds past an `if`
	fn(
		(a < b),
		() => {
			return (c) => d;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			if (h) return (x, y);
		},
		e > (f, g)
	);
	// An arrow function that no call takes: its parameter takes a pair, and one around it goes
	fn(
		(a < b),
		() => {
			(c) => d;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			(c) => d;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			return (c) => d;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			throw (c) => d;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			return (c) => (d) => h;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x: {
				return (c) => d;
			}
		},
		e > (f, g)
	);
	// A `<<`
	fn(
		(a << 1),
		() => {
			return (x, y);
		},
		e > (f, g)
	);
	// Ahead of a regex
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		e > /r/
	);
	// In an array, the lone argument of a call and a function expression's body
	fn(
		(a < b),
		[
			h.map(() => {
				return (x, y);
			})
		],
		e > (f, g)
	);
	fn(
		(a < b),
		[
			new H(() => {
				return (x, y);
			})
		],
		e > (f, g)
	);
	fn(
		(a < b),
		[
			h<T>(() => {
				return (x, y);
			})
		],
		e > (f, g)
	);
	fn(
		(a < b),
		[
			function () {
				return (x, y);
			}
		],
		e > (f, g)
	);
	// Behind a callee that reads as a parameter list, a call's argument and a `>` in one
	fn(
		(a < b),
		(k, l)(() => {
			return (x, y);
		}),
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		(k, l)(e > (f, g))
	);
	// The argument of an `import(…)`, a type of its own
	fn(
		(a < b),
		import(
			() => {
				return (x, y);
			}
		),
		e > (f, g)
	);
</script>
