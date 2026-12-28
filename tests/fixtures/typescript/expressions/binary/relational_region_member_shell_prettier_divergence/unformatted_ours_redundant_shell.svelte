<script lang="ts">
	// Between a sibling holding a `<` and a later sibling's `>` that may close the region, a pair
	// the author wrote around a member's object stays where the object is a name: right of the `<`
	fn(a < (c).d, e > (f, g));
	fn(a < (c.d).e, f > (g, h));
	fn(a < (c).d.e, f > (g, h));
	fn(a < (c).d(), e > (f, g));
	fn(a < (c).d[0], e > (f, g));
	// In an element of its own
	fn(a < b, !(c).d, e > (f, g));
	fn(a < b, (x) => !(c).d, e > (f, g));
	fn(a < b, 1 + (c).d, e > (f, g));
	fn(a < b, h((c).d), e > (f, g));
	fn(a < b, (c)[d + 1], e > (f, g));
	// A comment in the pair
	fn(a < (/* k */ c).d, e > (f, g));
	fn(a < (c /* k */).d, e > (f, g));
	fn(a < b, ((c) /* k */)[d + 1], e > (f, g));
	// The carriers
	new Cls(a < (c).d, e > (f, g));
	fn?.(a < (c).d, e > (f, g));
	obj.fn(a < (c).d, e > (f, g));
	const a1 = [a < (c).d, e > (f, g)];
	(a < (c).d, e > (f, g));
	const a2 = `${(a < (c).d, e > (f, g))}`;
	for (a < (c).d, e > (f, g); ;) {}
	// The follower is not read
	fn(a < (c).d, e > `t`);
	fn(a < (c).d, e > f);
	// A pair around any other object strips
	fn(a < (this).d, e > (f, g));
	fn(a < b, (h(c)).d, e > (f, g));
	fn(a < b, c!.d, e > (f, g));
	// So does one ahead of a `?.` or a call, a redundant second one and one around a superclass
	fn(a < b, (c)?.d, e > (f, g));
	fn(a < b, (c)(h).d, e > (f, g));
	fn(a < ((c)).d, e > (f, g));
	fn(a < b, class extends (c) {}, e > (f, g));
	fn(a < b, class extends ((c), d) {}, e > (f, g));
	// A `new` callee takes the one pair it needs, and so does an object an arrow body opens on
	fn(a < b, new (c(h)).d(k), e > (f, g));
	fn(a < b, () => ({ k: c })[d + 1], e > (f, g));
	// A pair directly behind the closing `>` strips, as do two around an object behind a `<<`
	fn(a << c, (b(h)), e > (c).d);
	fn(a << ((`t`)).d, e > (f, g));
	// A comment ahead of a pair a superclass opens on prints ahead of the superclass's own
	fn(a < b && c, class extends (/* k */ ((c.d).e).f) {}, e > (f, g));
	// Outside a region a comment stays with the token it binds
	class A extends ((/* k */ (b).c) || d) {}
	class B extends ((/* @__PURE__ */ (mixin))(c) || d) {}
	// The pair a sealed optional chain prints is the only one around it
	fn(a < b, ((c?.d)!).e(), e > (f, g));
	// A `[` on its own line ends the list, so the comparison whose break folds takes a pair
	fn(a < c.d
		[0], e > (f, g));
	// Outside a region the pair strips
	fn(a < (c).d);
	fn(a <= (c).d, e > (f, g));
	fn(g(a < (c).d), e > (f, g));
	// A pair the object needs stays anywhere
	fn(a < b, (c | d).e, k);
	fn(a < b, 1 + (c, d).e, f > (g, h));
	fn(a < b, typeof (c, d).e, f > (g, h));
</script>

{fn(a < (c).d, e > (f, g))}
<div data-attr={fn(a < (c).d, e > (f, g))}></div>
{#if fn(a < (c).d, e > (f, g))}<p>text</p>{/if}
