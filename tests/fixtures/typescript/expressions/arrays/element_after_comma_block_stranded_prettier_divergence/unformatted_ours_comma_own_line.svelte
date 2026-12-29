<script>
	// A block comment ending the comma's line stays there when the array breaks, and the
	// next element goes below
	const a = [
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
		, /* c */
		'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
		'cccccccccccccccccccccccccccccc'
	];

	// A run of blocks stays whole, each comment on the author's side of the comma
	const b = [
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
		, /* c1 */ /* c2 */
		'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
		'cccccccccccccccccccccccccccccc'
	];
	const c = [
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' /* c1 */
		, /* c2 */
		'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
		'cccccccccccccccccccccccccccccc'
	];

	// Only the comment that ends the comma's line - the one below it leads the next element
	const d = [
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
		, /* c1 */
		/* c2 */ 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
		'cccccccccccccccccccccccccccccc'
	];

	// An array a line comment or a nested array expands
	const e = [
		'aaaa'
		, /* c1 */
		'bbbb', // c2
		'cccc'
	];
	const f = [
		[1, 2]
		, /* c */
		[3, 4]
	];

	// The author's blank line below the comment is kept
	const g = [
		'aaaa'
		, /* c1 */

		'bbbb', // c2
		'cccc'
	];
	const h = [
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
		, /* c */

		'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
		'cccccccccccccccccccccccccccccc'
	];

	// Numbers fill their lines, and the comment ends one
	const i = [
		1000, 1001, 1002, 1003
		, /* c1 */
		1004, 1005, 1006, 1007, 1008, 1009, 1010, 1011, 1012, 1013, 1014, 1015, 1016, 1017, 1018, 1019,
		1020, 1021
		, /* c2 */
		1022
	];

	// A comment inside a pair the output keeps prints there, and the rule holds
	const m = [
		f(
			a // c1
		)
		, /* c2 */
		b
	];
	const n = [
		f(
			a
			/* c1 */
		)
		, /* c2 */
		b
	];

	// Contrast - an array that fits prints on one line
	const j = ['aaaa', /* c */ 'bbbb'];
	const k = [1, /* c */ 2];

	// Contrast - ahead of a hole the comment slides to the next real element
	const l = [
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
		,
		/* c */ 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
		'cccccccccccccccccccccccccccccc'
	];
</script>
