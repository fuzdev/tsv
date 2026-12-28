<script>
	// a blank the author wrote ahead of a shell-interior comment is authorship: it
	// survives the shell's erasure and separates the comment from the item above,
	// wherever the list is open for a reason of its own
	const {
		a1 = (1

		/* c */),
		b1,
		c1 // holds the pattern open
	} = x;

	function fn(
		a2 = (1

		/* c */),
		b2,
		c2 // holds the list open
	) {}

	// with nothing else to hold the pattern open, that blank doesn't open it
	const {
		a3 = (1

		/* c */),
		b3
	} = x;

	// nor does one behind the comma, since the comment leads the item the blank stood ahead of
	const {
		a4 = (1
		/* c */),

		b4
	} = x;

	// nor does the first, with the comma on a line of its own
	const {
		a5 = (1

		/* c */)
		,
		b5
	} = x;
</script>
