<script lang="ts">
	// an arrow, the last argument
	fn(lead, (a: { /* c1 */
		b: C;
		d: D;
	}) => {
		g(a);
	});

	// a `function`
	fn(lead, function (a: { /* c2 */
		b: C;
		d: D;
	}) {
		g(a);
	});

	// under `new`
	new Fn(lead, (a: { /* c3 */
		b: C;
		d: D;
	}) => {
		g(a);
	});

	// a generic `function`
	fn(lead, function <T>(a: { /* c4 */
		b: C;
		d: D;
	}) {
		g(a);
	});

	// an optional parameter
	fn(lead, (a?: { /* c5 */
		b: C;
		d: D;
	}) => {
		g(a);
	});

	// a destructured parameter's annotation
	fn(lead, ({
		b
	}: { /* c6 */
		b: C;
		d: D;
	}) => {
		g(b);
	});

	// a return type
	fn(lead, (a: { /* c7 */
		b: C;
		d: D;
	}): void => {
		g(a);
	});

	// a redundant paren shell around the object type
	fn(lead, (a: ({ /* c8 */
		b: C;
		d: D;
	})) => {
		g(a);
	});

	// the first argument
	fn((a: { /* c9 */
		b: C;
		d: D;
	}) => {
		g(a);
	}, lead);

	// a member call
	obj.method(lead, (a: { /* c10 */
		b: C;
		d: D;
	}) => {
		g(a);
	});

	// a doc block, and two blocks
	fn(lead, (a: { /** c11 */
		b: C;
		d: D;
	}) => {
		g(a);
	});
	fn(lead, (a: { /* c12 */ /* c13 */
		b: C;
		d: D;
	}) => {
		g(a);
	});

	// control: the comment-free twin takes the same layout
	fn(lead, (a: {
		b: C;
		d: D;
	}) => {
		g(a);
	});

	// control: written flat, the object type stays flat with the comment inline
	fn(lead, (a: { /* c14 */ b: C; d: D }) => {
		g(a);
	});

	// control: an own-line comment below the `{`-line block breaks the arguments out
	fn(
		lead,
		(a: { /* c15 */
			// c16
			b: C;
			d: D;
		}) => {
			g(a);
		}
	);

	// control: an own-line block breaks the arguments out
	fn(
		lead,
		(a: {
			/* c17 */
			b: C;
			d: D;
		}) => {
			g(a);
		}
	);

	// control: a directive on the `{` line is inert and stays there
	fn(lead, (a: { /* format-ignore */
		b: C;
		d: D;
	}) => {
		g(a);
	});
</script>

{fn(lead, (a: { /* c18 */
	b: C;
	d: D;
}) => {
	g(a);
})}
