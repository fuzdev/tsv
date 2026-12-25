<script lang="ts">
	// A pair around a `&` or a `|` ahead of a `<<` is no name a type-argument list could follow.
	// With a `>>>` ahead of a paren or a template further on, each line ahead of the controls
	// is comparisons and shifts

	fn(i < n, (b & 255) << 8, h >>> (32 - r));
	fn(i < n, (b | c) << 8, h >>> `t`);
	fn(i < n, k, (b & 255) << 8, h >>> (32 - r));
	const a1 = [i < n, (b & 255) << 8, h >>> (32 - r)];

	// Controls: a list, and a pair around arithmetic
	f<A, (B & C)[]>(x);
	fn(i < n, (b + c) << 8, h >>> (32 - r));
</script>

{fn(i < n, (b & 255) << 8, h >>> (32 - r))}
