<script lang="ts">
	// A block comment ending the comma's line stays there, and the next member goes below
	enum A {
		A1
		, /* c */
		B1 = 1 /* c1 */
		, /* c2 */
		C1
	}

	// The author's blank line below the comment is kept
	enum B {
		A2, /* c */

		B2
	}

	// A comment on its own line before the comma leads the next member, and so does the run
	// behind it
	enum C {
		A3,
		/* c1 */ /* c2 */
		B3
	}
</script>
