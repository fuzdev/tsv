<script lang="ts">
	// An own-line block comment ahead of the operator joins the operand's line, so a chain whose
	// every operator hugs stays flat: the hugged body sits one level in, at the first gap
	const a = b ??
		/* c */
		{
			k: 1
		};
	x = b ||
		/* c */
		[
			{
				k: 1
			}
		];

	// at a later gap
	x = b && { j: 2 } &&
		/* c */
		{
			k: 1
		};

	// a comment on each side of one operator, the second glued to the operand
	x = b ??
		/* c */
		/* d */ {
			k: 1
		};

	// a run of comments, and a multi-line one
	x = b ??
		/* c */
		/* d */
		{
			k: 1
		};
	x = b ??
		/* c
	d */
		{
			k: 1
		};

	// inside grouping parens around the operand, between blank lines, and ahead of a literal that
	// stays on one line
	x = b ??
		/* c */
		{
			k: 1
		};
	x = b ??
		/* c */

		{
			k: 1
		};
	x = b ??
		/* c */
		{ k: 1 };

	// a literal the width breaks
	x = b ??
		/* c */
		{
			key_1: 'value_1_aaaaaaaaaaaaaaaaaaaaaaaa',
			key_2: 'value_2_aaaaaaaaaaaaaaaaaaaaaaaa'
		};

	// in an argument, a cast and a parenthesized operand, and as a statement
	fn(
		b ??
			/* c */
			{
				k: 1
			}
	);
	x = (b ??
		/* c */
		{
			k: 1
		}) as T;
	x =
		(b ??
			/* c */
			{
				k: 1
			}) ||
		d;
	b ??
		/* c */
		{
			k: 1
		};

	// an own-line comment after the operator still breaks a line, so the body keeps the indent
	x = b ??
		/* c */
		{
			k: 1
		};
	x = b ??
		/* c */
		/* d */
		{
			k: 1
		};
</script>

<p
	title={b ??
		/* c */
		{
			k: 1
		}}
>
	text
</p>
