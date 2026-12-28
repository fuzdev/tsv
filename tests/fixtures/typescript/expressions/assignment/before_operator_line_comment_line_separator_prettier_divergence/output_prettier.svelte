<script lang="ts">
	a = 1; // c1
	a += 1; // c2
	a **= 1; // c3
	a >>>= 1; // c4
	a &&= 1; // c5
	a ??= 1; // c6

	// a member target
	a.b = 1; // c7

	// a chain
	a = b = 1; // c8

	// a block comment beside the line comment
	a = /* c9 */ 1; // c10
	a = /* c12 */ 1; // c11

	// a `for` head
	for (
		a = 1; // c13
		;
	) {}
</script>
