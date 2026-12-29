<script lang="ts">
	// Between a sibling holding a `<` and a later sibling's `>` that may close the region, a pair
	// the author wrote around a member's object stays, where the type grammar stops at the `.`
	check(lo < hi, (x).y, max > (lo + hi) / 2);
	check(lo < hi, /** @type {any} */ (x).y, max > (hi, lo));
	fn(a < b, (c).d > (e, f));
	fn(a < b, (c.d).e, f > (g, h));
	fn(a < b, (c).d.e, f > (g, h));
	fn(a < b, (c).d[0], e > (f, g));
	fn(a < b, (import('x')).d, e > (f, g));
	// Inside an operand, an array, an object, an index, a template and an arrow body
	fn(a < b, h | (c).d, e > (f, g));
	fn(a < b, [(c).d], e > (f, g));
	fn(a < b, [...(c).d], e > (f, g));
	fn(a < b, { k: (c).d }, e > (f, g));
	fn(a < b, h[(c).d], e > (f, g));
	fn(a < b, `${(c).d}`, e > (f, g));
	fn(a < b, () => (c).d, e > (f, g));
	// Past an arrow function's block body
	fn(
		a < b,
		() => {
			d(h);
		},
		(c).d,
		e > (f, g)
	);
	// A comment in the pair
	fn(a < b, (/* k */ c).d, e > (f, g));
	fn(a < b, ((c)) /* k */.d, e > (f, g));
	// Where the bare spelling reads the same, both authorings stay
	fn(a < b, (c).d(), e > (f, g));
	fn(a < b, c.d(), e > (f, g));
	// A pair the object needs stays anywhere
	fn(a < b, (typeof c).d, e > (f, g));
	fn(a < b, (c | d).e, f > (g, h));
	fn(a < b, 5..toFixed(), e > (f, g));
	// Behind a `<<`, a later `<` opens a list of its own, which the pair ends
	fn(a << 1, (b) < c, ((e)).f > (f, g));
	fn(1 << 4, (i + 1) < n, (item).size > (limit - 1) * 2);
	// A redundant second pair strips
	fn(a < b, ((c)).d, e > (f, g));
	fn(a < b, (c)
		.d > (e, f));
</script>

{fn(a < b, (c).d > (e, f))}
<div data-attr={fn(a < b, (c).d > (e, f))}></div>
{#if fn(a < b, (c).d, e > (f, g))}<p>text</p>{/if}
