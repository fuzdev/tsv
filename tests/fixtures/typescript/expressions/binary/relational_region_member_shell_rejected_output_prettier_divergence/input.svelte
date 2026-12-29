<script lang="ts">
	// Between a sibling holding a `<` and a later sibling's `>` that may close the region, a pair
	// the author wrote around a member's object stays
	const x1 = [a < b, , (c).d > (e, f)];
	const x2 = [a << b, (c.d.e)[0], e > (f, g)];
	// So do the pair around a superclass that opens on a `(` and the one it opens on
	const x3 = [a < b, [...class extends ((f)(h)) {}], e > (f, g)];
	// Behind a `<<` so do a pair around a member that opens on such a pair, and one around a name
	const x4 = [a << ((c).d), e > (f, g)];
	const x5 = [a << (b), (h), (c).d, e > (f, g)];
	const x6 = [y || a << (b), (h), (c).d, e > (f, g)];
	// Behind an assertion's `>` a pair around a member that opens on such a pair stays
	const x7 = [a << b, <T>((c).d), e > (f, g)];
	// In a comparison another chains onto, whose own pair opens on it
	const x8 = [a < b, ((k).z < (c).d) > (f, g)];
</script>
