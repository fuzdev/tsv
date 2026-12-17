<script lang="ts">
	// an own-line comment at the head of an angle-bracket assertion operand's left spine leads
	// the operand on a continuation line, as one written right after the `>` does
	const a = <T>(
		// c
		b
	)();

	const d = <T>(
		// c
		e
	).f;

	// an operand that needs its own parens keeps them below the comment
	const g = <T>((
		// c
		h
	).i || j);

	// a block comment there leads the operand on the `>` line, as right after the `>`
	const k = <T>(
		/* c */
		l
	).m;
</script>
