<script lang="ts">
	// The pair around the comparison that closes the region stays in every comma list
	fn(a < b, ((c > d)));
	new Cls(a < b, ((c > d)));
	fn?.(a < b, ((c > d)));
	obj.fn(a < b, ((c > d)));
	const a1 = [a < b, ((c > d))];
	(a < b, ((c > d)));
	const a2 = `${(a < b, ((c > d)))}`;
	import(a < b, ((c > d)));
	for (a < b, ((c > d)); ;) {}
	for (; ; a < b, ((c > d))) {}
	for (; ; a < b, ((c > <U>d))) {}
	// Neither the closer's follower nor a bracket around the pair decides whether it stays
	fn(a < b, ((c > d)) && e);
	fn(a < b, ((c > d)) ? e : f);
	fn(a < b, [((c > d))]);
	fn(a < b, { p: ((c > d)) });
	fn(a < b, g(((c > d))));
	// The bare spelling stays bare
	fn(a < b, c > d);
	fn(a < b, c > d && e);
	// Redundant pairs strip where no region is open, or around a node holding neither end of it
	fn(a <= b, c > d);
	fn(a, c > d);
	fn(c > d, a < b);
	fn(a < b, c >= d);
	fn(a < b, c >> d);
	fn(a < b, c + d, e > f);
</script>

<!-- Bounds checks whose second test is paired -->
{check(lo < hi, ((max > (hi - lo) / 2)) && ok)}
{check(lo < hi, ((max > (hi - lo) / 2)) === ok)}
{check(lo < hi, ((max > (hi - lo) * step)))}
{assert(i < arr.length, ((total > (arr.length - i) * size)) || ok)}
{clamp(x < min, ((x > (max - min) / 2)) ? max : min)}
{check(lo < hi, ((max > (hi as number))) && ok)}
{check(lo < hi, ((max > `${hi}px`)) && ok)}
<Comp prop={useMemo(lo < hi, (x) => ((x > (lo + hi) / 2)) && ok)} />
<div class={[x < lo, ((x > (lo + w) * n)) || ok]}></div>
{#if check(lo < hi, ((max > (hi - lo) / 2)) && ok)}<p>text</p>{/if}

<!-- The pair can stand anywhere in the element, around any node holding the closer -->
{fn(a < b, ((c > (d, e) && f)))}
{fn(a < b, (((c > (d, e))) && f) || g)}
{fn(a < b, f && ((c > (d, e))))}
{fn(a < b, f ? g : ((c > (d, e))))}
{fn(a < b, ((f ? g : c > (d, e))))}
{fn(a < b, (x) => ((c > (d, e))))}
{fn(a < b, (((x) => c > (d, e))))}
{fn(a < b, x = ((c > (d, e))))}
{fn(a < b, ((c > (d && e))))}
{fn(a < b, f, ((c > (d, e))), g)}

<!-- A `<` whose right operand holds the closer: the same region inside one chain -->
{a < b < ((c >> (d, e)))}
{a < b < ((c >> `t`))}
