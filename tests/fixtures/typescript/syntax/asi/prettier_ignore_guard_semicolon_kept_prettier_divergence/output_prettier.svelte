<script lang="ts">
	// a frozen construct whose `;` stays below a comment, where the comment is not a directive for
	// what follows

	// the `while` of a `do` follows the body
	do
		// prettier-ignore
		b( 1 );
	while (
		// prettier-ignore
		c
	);

	// an `else` follows a body that is a label's or a loop's
	if (a)
		l:
		// prettier-ignore
		b( 1 )
	// prettier-ignore
	;
	else c(2);
	if (a)
		while (b)
			// prettier-ignore
			b( 1 )
	// prettier-ignore
	;
	else c(2);
	if (a)
		for (const x of y)
			// prettier-ignore
			b( 1 )
	// prettier-ignore
	;
	else c(2);

	// a plain comment ahead of a class property's `;`
	class A {
		// prettier-ignore
		a  =  1;
		// c1
		[b] = 2;
	}

	// control: a directive behind a property on its line leaves the next member free
	class B {
		a = 1; /* prettier-ignore */
		[b] = 2;
	}
</script>
