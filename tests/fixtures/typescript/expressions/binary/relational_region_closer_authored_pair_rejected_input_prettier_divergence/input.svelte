<script lang="ts">
	// Bounds checks whose second test is paired
	check(lo < hi, (max > (hi - lo) / 2) && ok);
	check(lo < hi, (max > (hi - lo) * step));
	assert(i < arr.length, (total > (arr.length - i) * size) || ok);
	clamp(x < min, (x > (max - min) / 2) ? max : min);
	check(lo < hi, (max > (hi as number)) && ok);
	useMemo(lo < hi, (x) => (x > (lo + hi) / 2) && ok);
	const a1 = [x < lo, (x > (lo + w) * n) || ok];
	// Every other comma list
	new Cls(a < b, (c > (d, e)));
	(a < b, (c > (d, e)));
	const a2 = `${(a < b, (c > (d, e)))}`;
	import(a < b, (c > (d, e)));
	for (a < b, (c > (d, e)); ;) {}
	for (; ; a < b, (c > (d, e))) {}
	for (; ; a < b, (c > (d, e)) && f) {}
	class A extends (a < b, (c > (d, e))) {}
	// A pair around an `await` operand and the comparison's own
	fn(a < b, (c > (await d)) == e);
	// One comparison chain
	x = a < b < (c >> (d, e));
</script>
