<script lang="ts">
	// A block comment its author gave a line of its own ahead of a member the chain calls keeps that
	// line, whether or not the call would join its head

	class C extends B {
		#p;
		m() {
			// Private member
			this./* c */
			#p();

			// Private member, chain broken
			this./* c */
			#p()
				.b()
				.c();

			Foo./* c */
			#p();

			// Private member, a head no call joins
			longid./* c */
			#p();

			// JSDoc cast
			this./** @type {T} */
			a();

			this./** @satisfies {T} */
			a();

			super./** @type {T} */
			a();

			Foo./** @type {T} */
			a();

			// JSDoc cast, a head no call joins
			longid./** @type {T} */
			a();

			// Non-null callee
			/* c */
			this.a!();

			/* c */
			this.a!().b();

			/* c */
			super.a!();

			const v =
				/* c */
				this.a!();

			// Non-null callee, a head no call joins
			/* c */
			longid.a!();
		}
	}
</script>
