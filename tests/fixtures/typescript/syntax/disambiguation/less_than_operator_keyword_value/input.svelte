<script lang="ts">
	// `unique` and `keyof` are type operators only inside a type. On the right of a `<`
	// they are ordinary value names: the type the operator could begin ends where the
	// type grammar stops (`unique(xs)` before `.length`, `unique[i]` before `&&`), and
	// any token there but `,` or the list's `>` makes each `<` below the less-than
	// operator, whatever follows the later `>` (a parenthesized operand, a template).
	const a1 = n < unique(xs).length && m > (k + 1) / 2;
	const a2 = n < unique[i] && m > (k ?? 0);
	const a3 = n < unique - 1 && m > `t`;
	const a4 = n < unique && m > (k ?? 0);
	const a5 = n < keyof(b, c) && m > (k ?? 0);
	const a6 = n < keyof - 1 || m > `t`;

	// An `import` head is read the same way: the type it could begin ends with its member
	// run, and the operator past that makes the `<` a comparison.
	const b1 = n < import.meta.env.MIN || n > (max ?? 0);
	const b2 = n < import.meta.env.MIN.length && m > `t`;
	const b3 = n < import(x).then && m > (k ?? 0);

	// With no `(` behind it, the head's member run ahead of a `,` ends no list either.
	f(n < import.meta.env.MIN, m > (k ?? 0));
	g(n < typeof import.meta.url, m > (k ?? 0));

	// The same readings in the other positions an operand takes.
	if (n < import.meta.env.MIN || n > (max ?? 0)) f();
	xs.filter((x) => x.n < unique && x.m > (lim ?? 0));
	g(n < unique(xs).length && m > (k + 1) / 2);

	// The reading holds where the chain breaks, after its `<` and its `>`.
	const e1 =
		(n < unique - 1 + m) >
		(lowerBoundaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? 0);
	const e2 =
		(n < unique - 1 + m) >
		(lowerBoundaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? 0);

	// A statement ends the operand: the `>` of the next statement is no list's close.
	const d1 = n < unique;
	const d2 = m > (k ?? 0);
	const d3 = n < import.meta.env.MIN;
	const d4 = (x: number) => x > (k ?? 0);

	// A complete type behind the operator, closed by `>`, still opens type arguments.
	const c1 = fn<unique symbol>(x);
	const c2 = fn<keyof T>(x);
	const c3 = fn<keyof T | U>(x);
	const c4 = fn<import('x').T>(y);
	const c5 = fn<unique -1>(t, u);
	const c6 = fn<import('x').T, U>(y);
</script>

{#if n < import.meta.env.MIN || n > (max ?? 0)}
	<p>{n < unique(xs).length && m > (k + 1) / 2}</p>
{/if}
