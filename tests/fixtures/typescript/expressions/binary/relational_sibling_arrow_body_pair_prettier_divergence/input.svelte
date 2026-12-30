<script lang="ts">
	// Between a sibling that ends on a `<` and a later sibling's `>` a `(` or a template follows,
	// an arrow function's block body reads as a type literal: the comparison ahead takes a pair
	// A pair the printer adds in the body
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			throw (x, y);
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			return (x = y);
		},
		e > (f, g)
	);
	// One it strips, and a `;` it drops
	fn(
		(a < b),
		() => {
			x;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x;
		},
		e > (f, g)
	);
	// A body no line of which changes
	fn(
		(a < b),
		() => {
			const u = x;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			g(h).k();
		},
		e > (f, g)
	);
	fn(
		(a < b),
		(h) => {
			return g(h).k;
		},
		e > (f, g)
	);
	// An arrow function passed to a call in the body, and one behind a conditional's `?`
	fn(
		(a < b),
		() => {
			g((c) => d);
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			g(h, (c) => d);
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			g((c) => {});
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			g<T>((c) => d);
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			g((c) => (c ? d : h));
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			g((c) => {
				return d;
			});
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			g((c) => d).h();
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			g ? (c) => d : h;
		},
		e > (f, g)
	);
	// An arrow function that no call takes, and a label's member of a pair
	fn(
		(a < b),
		() => {
			((c) => d)(h);
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			return ((c) => d)(h);
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			return (c): T => d;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x: (c) => d;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x: [(c) => d];
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x: () => {
				y: (c) => d;
			};
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x: c.d;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x: [c.d.e];
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x: `${c.d}`;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x: h | c.d;
		},
		e > (f, g)
	);
	fn(
		(a < b),
		() => {
			x: (c | d).e;
		},
		e > (f, g)
	);
	// The comparison at the end of an operand, and two of them
	fn(
		k || (a < b),
		() => {
			return (x, y);
		},
		e > (f, g)
	);
	fn(
		(a < b),
		(c < d),
		() => {
			return (x, y);
		},
		e > (f, g)
	);
	// Ahead of a template and of a grouping an operator follows
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		e > `t`
	);
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		e > (h + 1) * 2
	);
	// In an array, an object, and an operand
	const x1 = [
		(a < b),
		() => {
			return (x, y);
		},
		e > (f, g)
	];
	fn(
		(a < b),
		{
			k: () => {
				return (x, y);
			}
		},
		e > (f, g)
	);
	fn(
		(a < b),
		h |
			(() => {
				return (x, y);
			}),
		e > (f, g)
	);
	// Ahead of the pair that ends an optional chain, and one the author wrote around a number
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		e > (h?.map(l)).length
	);
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		e > (h?.i)()
	);
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		e > (1)!.d
	);
	// Bare where no list commits: ahead of a name, and at a call's arguments
	fn(
		a < b,
		() => {
			return (x, y);
		},
		e > h
	);
	fn(
		a < b,
		h(() => {
			return (x, y);
		}),
		e > (f, g)
	);
	fn(
		a < b,
		() => {
			return (x, y);
		},
		h(e > (f, g))
	);
</script>

{fn(
	(a < b),
	() => {
		return (x, y);
	},
	e > (f, g)
)}
