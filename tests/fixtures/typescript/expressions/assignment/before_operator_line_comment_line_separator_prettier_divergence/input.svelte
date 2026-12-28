<script lang="ts">
	a // c1
		= 1;
	a // c2
		+= 1;
	a // c3
		**= 1;
	a // c4
		>>>= 1;
	a // c5
		&&= 1;
	a // c6
		??= 1;

	// a member target
	a.b // c7
		= 1;

	// a chain
	a = b // c8
		= 1;

	// a block comment beside the line comment
	a /* c9 */ // c10
		= 1;
	a // c11
		/* c12 */ = 1;

	// a `for` head
	for (
		a // c13
			= 1;
		;
	) {}
</script>
