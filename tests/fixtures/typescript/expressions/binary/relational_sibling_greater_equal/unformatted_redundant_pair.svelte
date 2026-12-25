<script lang="ts">
	// A `>=` is one token, so its `>` closes no type-argument list. With a `>` ahead of a paren
	// or a template further on, each line ahead of the controls is comparisons

	// The `>=` in a later comma sibling
	fn(a < b, (c >= d), e > (f, g));
	fn(a < b, (c >= d), e > `t`);
	fn(a < b, (c >= d), e >= f, g > (h, i));
	fn(i < n, (j >= m), k > (l + 1) * 2);
	const a1 = [a < b, (c >= d), e > (f, g)];

	// The `>=` behind the `<` operand itself
	const b1 = (c < d >= e) || f > (g, h);
	fn(c < d >= e, f > (g, h));
	fn(a < b.c >= d, e > (f, g));
	fn(a < b, c < d >= e, f > (g, h));

	// Controls: a list, siblings with a `>>`, and a `>=` ahead of a `>>`
	f<A, B>(x);
	fn(a < b, c >> d, e > (f, g));
	fn(a < b, (c >= d), e >> (f, g));
</script>

{fn(a < b, (c >= d), e > (f, g))}
