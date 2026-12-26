<script lang="ts">
	// An own-line block comment between a chain head and its first call keeps its line, and the
	// call follows on the next, also for the heads a call joins when no comment separates them

	// `this`
	this.
		/* c */
		a();

	// Short identifier in a statement
	x.
		/* c */
		a();

	// Factory names
	Foo.
		/* c */
		a();

	$.
		/* c */
		a();

	// Factory property
	x.P.
		/* c */
		a();

	x.y.P.
		/* c */
		a();

	// More calls behind it
	this.
		/* c */
		a()
		.b();

	// Optional call with type arguments
	this?.
		/* c */
		a<T>(b);

	// Several comments
	this
		/* c1 */
		/* c2 */
		.a();

	// Own-line comment behind one on the head's line
	this /* c1 */
		/* c2 */
		.a();

	// Comment on the `.` line
	this
		/* c */ .a();

	// Declarator
	const v1 = this.
		/* c */
		a();

	const v2 = Foo.
		/* c */
		a();

	const v3 = this.
		/* c */
		a()
		.b();

	// Assignment
	v = this.
		/* c */
		a();

	// Wrapped value
	v = await this.
		/* c */
		a();

	// Argument
	f(
		this.
			/* c */
			a()
	);

	// Arrow body
	const fn = () =>
		this.
			/* c */
			a();

	// `super` and `return`
	class A extends B {
		m() {
			super.
				/* c */
				a();
			return (
				this.
					/* c */
					a()
			);
		}
	}

	// A head no call joins
	longid.
		/* c */
		a();
</script>
