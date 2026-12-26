<script>
	// an `in` that is the value of an assignment in a header keeps its pair, below a comment
	// after the `=` in one part of a sequence
	for (a = /* c */
	(b in c), d; ;) {}
	for (
		a =
			/* c */
			(b in c),
			d;
		;
	) {}
	for (d, a = /* c */
	(b in c); ;) {}

	// as the last value of a chain
	for (a = b = (c = d in e); ;) {}
	for (a = (b += c in d); ;) {}

	// and below a directive in one
	for (
		a =
			b =
			(c =
				// prettier-ignore
				d  in  e),
			f;
		;
	) {}
</script>
