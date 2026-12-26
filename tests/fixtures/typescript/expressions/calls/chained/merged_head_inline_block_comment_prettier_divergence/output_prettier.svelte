<script lang="ts">
	// A block comment on the head's line, ahead of the first call: the call stays on the head's
	// line, as it does with no comment

	// `this`
	this /* c */
		.a();

	// Short identifier in a statement
	x /* c */
		.a();

	// Factory name
	$ /* c */
		.a();

	// More calls behind it
	this /* c */
		.a()
		.b();

	// Declarator
	const v = this /* c */
		.a();

	// Argument
	f(
		this /* c */
			.a()
	);

	// A block that spells a directive
	this /* prettier-ignore */
		.a();

	// Multi-line comment
	this /* c
	d */
		.a();

	// `super` and `return`
	class A extends B {
		m() {
			super /* c */
				.a();
			return this /* c */
				.a();
		}
	}
</script>
