<script lang="ts">
	// In a sequence a line comment breaks, a run glued to the next operand leads it whole
	(a, // c0
		b,
		/* c1 */ /* c2 */ c);
	(d, // c0
		e,
		/* c1 */ /* c2
c2 */ f);
	const g =
		(h, // c0
		i,
		/* c1 */ /* c2 */ j);
	k(
		(l, // c0
		m,
		/* c1 */ /* c2 */ n)
	);

	// Each side of the comma keeps its own comments
	(o, // c0
		p /* c1 */,
		/* c2 */ /* c3 */ q);

	// A comment on a line of its own ahead of the run does not split it
	(r, // c0
		s,
		/* c1 */
		/* c2 */ /* c3 */ t);
</script>
