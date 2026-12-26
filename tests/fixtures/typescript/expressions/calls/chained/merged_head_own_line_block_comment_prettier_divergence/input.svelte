<script lang="ts">
	// A block comment its author gave a line of its own ahead of a member the chain calls keeps that
	// line, whether or not the call would join its head

	class C extends B {
		#p;
		m() {
			// Private member
			this
				/* c */
				.#p();

			// Private member, chain broken
			this
				/* c */
				.#p()
				.b()
				.c();

			Foo
				/* c */
				.#p();

			// Private member, a head no call joins
			longid
				/* c */
				.#p();

			// JSDoc cast
			this
				/** @type {T} */
				.a();

			this
				/** @satisfies {T} */
				.a();

			super
				/** @type {T} */
				.a();

			Foo
				/** @type {T} */
				.a();

			// JSDoc cast, a head no call joins
			longid
				/** @type {T} */
				.a();

			// Non-null callee
			this
				/* c */
				.a!();

			this
				/* c */
				.a!()
				.b();

			super
				/* c */
				.a!();

			const v = this
				/* c */
				.a!();

			// Non-null callee, a head no call joins
			longid
				/* c */
				.a!();
		}
	}
</script>
