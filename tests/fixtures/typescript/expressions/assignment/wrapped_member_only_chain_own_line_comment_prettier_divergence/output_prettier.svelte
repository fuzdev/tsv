<script lang="ts">
	// An own-line `//` in a chain with no call keeps its line, and a wrapped chain hangs under the
	// `=`

	// Unwrapped
	v =
		// c
		x.a.b;

	// `await`
	v =
		await // c
		x.a.b;

	// `!`
	v =
		!// c
		x.a.b;

	// Declarator
	const v1 =
		await // c
		x.a.b;

	// Own-line block ahead of a computed member
	v =
		await /* c */
		x[k];

	// Past the last call of a chain that holds one
	v =
		await // c
		f().a;
</script>
