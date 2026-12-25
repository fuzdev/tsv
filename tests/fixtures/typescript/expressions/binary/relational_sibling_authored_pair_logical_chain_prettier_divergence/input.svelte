<script lang="ts">
	// A pair inside a chain of one logical operator stays
	check(a && (b && lo < hi), max > (hi - lo) * step);
	check(a || (b || lo < hi), max > (hi - lo) * step);
	check(a ?? (b ?? lo < hi), max > (hi - lo) * step);
	assert(obj && (obj.arr && i < obj.arr.length), size > (hi - lo) / 2);
	const a1 = [a && (b && lo < hi), max > (hi - lo) * step];
	check(() => a && (b && lo < hi), max > (hi - lo) * step);
	(a && (b && c < d), e > (f, g));
	for (a && (b && c < d), e > (f, g); ;) {}
	// Every pair on the way down to the comparison stays
	fn(a && (b && (c && d < e)), f > (g, h));
	fn(a && (b && (c < d)), e > (f, g));
	// A block comment stays on its side of the pair
	fn(a && (/* k */ b && c < d), e > (f, g));
	fn(a && /* k */ (b && c < d), e > (f, g));
	fn(a && (b && c < d) /* k */, e > (f, g));
</script>

{check(a && (b && lo < hi), max > (hi - lo) * step)}
<div data-attr={check(a && (b && lo < hi), max > (hi - lo) * step)}></div>
{#if check(a && (b && lo < hi), max > (hi - lo) * step)}<p>text</p>{/if}
