<script lang="ts">
	// A `<` whose right operand is a `<<` shift, with a `>>>` ahead of a `(` or a template
	// further on. Read as brackets the angles balance (`<`, `<<` and `>>>`), but a type opens
	// with a `<` only as a generic function type: tsc and acorn-typescript read each line
	// ahead of the controls as comparisons and shifts
	const a1 = i < n
		<< 1 || h >>> (32 - r);
	const a2 = i < n
		<< s || h >>> (32 - r);
	const a3 = i < n
		<< s.k && h >>> (32 - r);
	const a4 = i < n
		<< s(0) ? h >>> (32 - r) : 0;
	const a5 = i < n
		<< (s + 1) || h >>> `t`;
	const a6 = i < n.k
		<< 1 || h >>> (32 - r);
	const a7 = i < (n & m)
		<< 1 || h >>> (32 - r);
	const a8 = i < n
		<< s >= m || h >>> (32 - r);
	const a9 = i < n
		<< (s >> 1) || h >>> (32 - r);

	// The region runs on through a comma
	fn(i < n
		<< 1, h >>> (32 - r));
	fn(i < n
		<< s.k, k, h >>> (32 - r));
	fn(i < n
		<< s, (h >> k) >>> (32 - r));
	const b1 = [i < n
		<< 1, h >>> (32 - r)];
	const b2 = { a: i < n
		<< 1, b: h >>> (32 - r) };

	if (i < n
		<< 3 && h >>> (32 - r)) {
	}

	// Controls: a generic function type behind the `<<` keeps the list, and a pair around
	// either shift ends the region
	const c1 = f<a<b<<T>(x: T) => T>>>(y);
	const c2 = (i < n
		<< 1) | (h >>> (32 - r));
</script>

{i < n
		<< 1 || h >>> (32 - r)}
