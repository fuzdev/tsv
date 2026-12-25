<script lang="ts">
	// A block comment leading the comparison stays inside the pair
	fn(a < b, (/* k */ c > d));
	const a1 = [a < b, (/* k */ c > d)];
	import(a < b, (/* k */ c > d));
	for (a < b, (/* k */ c > d); ;) {}
	for (; ; a < b, (/* k */ c > d)) {}
	(a < b, (/* k */ c > d));
	fn(a < b, (/* k */ c > d) && e);
	// A block comment ahead of the pair stays ahead of it
	fn(a < b, /* k */ (c > d));
	const a2 = [a < b, /* k */ (c > d)];
	import(a < b, /* k */ (c > d));
	for (a < b, /* k */ (c > d); ;) {}
	for (; ; a < b, /* k */ (c > d)) {}
	(a < b, /* k */ (c > d));
	fn(a < b, /* k */ (c > d) && e);
	// A block comment behind the pair stays behind it
	fn(a < b, (c > d /* k */));
	const a3 = [a < b, (c > d /* k */)];
	import(a < b, (c > d /* k */));
	for (a < b, (c > d /* k */); ;) {}
	for (; ; a < b, (c > d /* k */)) {}
	fn(a < b, (c > d /* k */) && e);
	// A line comment behind the pair ends the element's line
	fn(
		a < b,
		(c > d // k
		)
	);
	const a4 = [
		a < b,
		(c > d // k
		)
	];
	// A bundler annotation ahead of a `(` stands ahead of the pair
	fn(a < b, (/* @__PURE__ */ (() => 1)() > c));
	const a5 = [a < b, (/* @__PURE__ */ (() => 1)() > c)];
	import(a < b, (/* @__PURE__ */ (() => 1)() > c));
	for (a < b, (/* @__PURE__ */ (() => 1)() > c); ;) {}
	for (; ; a < b, (/* @__PURE__ */ (() => 1)() > c)) {}
	(a < b, (/* @__PURE__ */ (() => 1)() > c));
</script>
