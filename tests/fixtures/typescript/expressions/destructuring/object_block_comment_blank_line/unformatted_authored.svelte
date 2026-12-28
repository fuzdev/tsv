<script lang="ts">
	// a blank line between two properties keeps the pattern open, also behind a comment that
	// trails the first of them
	const {
		a1 /* c */

		, b1
	} = o;
	const {
		a2: d2 /* c */,

		b2
	} = o;
	const {
		a3 = 1 /* c */,

		b3
	} = o;
	const {
		a4 /* c1 */ /* c2 */,

		b4
	} = o;
	const {
		a5 /* c1 */

		/* c2 */, b5
	} = o;

	// a pair of comments leading the second property, with the blank line below the pair
	const {
		a6
		/* c1 */ /* c2 */

		, b6
	} = o;

	// between later properties, and ahead of a rest
	const {
		a7,
		b7 /* c */,

		c6
	} = o;
	const {
		a8 /* c */,

		...b8
	} = o;

	// a default's stripped parens hold the comment, and the blank follows the comma
	const {
		a9 = (1 /* c */),

		b9
	} = o;

	// every host prints the pattern the same way
	const {
		x: {
			a10 /* c */,

			b10
		}
	} = o;
	({
		a11 /* c */,

		b11 } = o);
	function f({
		a12 /* c */,

		b12
	}) {}
	const g = ({ a13 /* c */,

		b13 }) => 1;
	for (const {
		a14 /* c */,

		b14
	} of o) {
	}
	try {
		h();
	} catch ({
		a15 /* c */,

		b15
	}) {
		h();
	}
	let {
		value /* the current value */,

		onchange
	}: Props = $props();

	// no blank line between the two properties - the pattern stays on one line
	const {
		a16 /* c */,
		b16
	} = o;
	const {
		a17,
		/* c1 */ /* c2 */
		b17
	} = o;

	// the blank is not on the line below the property: the comment has a line of its own, or
	// the comma does
	const {
		a18
		/* c */,

		b18
	} = o;
	const {
		a19 /* c */
		,

		b19
	} = o;

	// nor is it between two properties: a default's stripped parens hold it, or it is below the
	// last property
	const {
		a20 = (1 /* c */

		), b20
	} = o;
	const {
		a21, b21 /* c */

	} = o;

	// an array pattern doesn't open on a blank line
	const [
		a22 /* c */,

		b22
	] = o;

	// a pattern in an array pattern, and one of two parameters
	const [{ a23 /* c */,
  	
		b23 }] = o;
	function f2(p, { a24 /* c */

		, b24 }) {}

	// two lines of comments, each a pair, with the blank line below the second
	const { a25,
		/* c1 */ /* c2 */
		/* c3 */ /* c4 */

		b25 } = o;
</script>

{#each xs as x}
	{@const {
		a /* c */,

		b
	} = x}
	{a}{b}
{/each}

{#snippet s({
	a /* c */,

	b
})}
	{a}{b}
{/snippet}
