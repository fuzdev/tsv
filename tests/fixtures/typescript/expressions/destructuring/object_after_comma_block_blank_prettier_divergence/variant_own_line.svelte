<script lang="ts">
	// a block comment ending the comma's line with a blank line below it: the comment stays on
	// that line and the blank keeps the pattern open
	const {
		a1,
		/* c */

		b1
	} = o;
	const {
		a2: d2 = 1,
		/* c1 */ /* c2 */

		b2
	} = o;
	const {
		a3 /* c1 */,
		/* c2 */

		b3
	} = o;
	const {
		a4,
		/* c1 */

		/* c2 */ b4
	} = o;
	const {
		a5,
		/* c */

		...b5
	} = o;

	// every host prints the pattern the same way
	({
		a6,
		/* c */

		b6
	} = o);
	const f = ({
		a7,
		/* c */

		b7
	}) => 1;

	// an object literal takes the same form
	const x = {
		a8,
		/* c */

		b8
	};

	// no blank line below the comment - the pattern stays on one line
	const { a9, /* c */ b9 } = o;

	// an array pattern doesn't open on a blank line
	const [a10, /* c */ b10] = o;
</script>
