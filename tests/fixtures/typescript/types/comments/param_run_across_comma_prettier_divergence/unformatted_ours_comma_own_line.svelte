<script lang="ts">
	// A block comment on a line of its own before the comma and one behind the comma both lead
	// the next parameter, in the author's order
	type A = (a: B
	/* c1 */, /* c2 */
	c: D) => void;
	type E = new (a: B
	/* c1 */, /* c2 */
	c: D) => void;
	type F = abstract new (a: B
	/* c1 */, /* c2 */
	c: D) => void;
	interface G {
		(a: B
		/* c1 */, /* c2 */
		c: D): void;
		new (a: B
		/* c1 */, /* c2 */
		c: D): void;
		h(a: B
		/* c1 */, /* c2 */
		c: D): void;
	}
	declare function i(a: B
	/* c1 */, /* c2 */
	c: D): void;
	function j(a: B
	/* c1 */, /* c2 */
	c: D): void;
	function j() {}

	// A run on each side of the comma
	type K = (a: B
	/* c1 */ /* c2 */, /* c3 */ /* c4 */
	c: D) => void;
	interface L {
		m(a: B
		/* c1 */ /* c2 */, /* c3 */ /* c4 */
		c: D): void;
	}

	// A comment on the parameter's own line stays before the comma
	type N = (a: B /* c1 */
	/* c2 */, /* c3 */
	c: D) => void;
	interface O {
		p(a: B /* c1 */
		/* c2 */, /* c3 */
		c: D): void;
	}

	// Beside a line comment, each on its line
	type Q = (
		a: B
		// c1
		, /* c2 */
		c: D
	) => void;
	type R = (
		a: B
		/* c1 */, // c2
		c: D
	) => void;
	type S = (
		a: B
		/* c1 */, /* c2 */ // c3
		c: D
	) => void;
</script>
