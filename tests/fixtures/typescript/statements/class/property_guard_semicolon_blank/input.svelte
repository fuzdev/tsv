<script lang="ts">
	// a blank line ahead of the `;` that ends a class property separates it from the next
	// member, as one after the `;` does

	class A {
		a = 1;

		[b] = 2;
	}

	class B {
		static a = 1;

		['b'] = 2;

		*c() {}
	}

	// a property with no value
	class J {
		declare a: 1;

		[b] = 2;
	}

	// a `;` on a line of its own
	class C {
		a = 1;

		b = 2;
	}

	// one blank line where the author wrote one on each side
	class D {
		a = 1;

		b = 2;
	}

	// below a comment
	class E {
		a = 1;
		// c

		[b] = 2;
	}
	class F {
		a = 1; // c

		[b] = 2;
	}

	class I {
		a = 1;

		// c

		[b] = 2;
	}

	// ahead of a comment
	class G {
		a = 1;

		// c
		[b] = 2;
	}

	// control: none written, none printed
	class H {
		a = 1;
		[b] = 2;
	}
</script>
