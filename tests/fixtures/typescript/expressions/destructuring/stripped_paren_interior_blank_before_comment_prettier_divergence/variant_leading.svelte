<script>
	// a blank the author wrote ahead of a shell-interior comment is authorship: it
	// survives the shell's erasure and separates the comment from the item above,
	// wherever the list is open for a reason of its own
	const {
		/* c */ a1 = 1,
		b1,
		c1 // holds the pattern open
	} = x;

	function fn(
		/* c */ a2 = 1,
		b2,
		c2 // holds the list open
	) {}

	// with nothing else to hold the pattern open, that blank doesn't open it
	const { /* c */ a3 = 1, b3 } = x;

	// nor does one behind the comma, since the comment leads the item the blank stood ahead of
	const {
		/* c */ a4 = 1,

		b4
	} = x;

	// nor does the first, with the comma on a line of its own
	const { /* c */ a5 = 1, b5 } = x;
</script>
