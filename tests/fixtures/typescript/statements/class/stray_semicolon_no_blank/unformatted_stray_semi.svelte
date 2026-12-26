<script lang="ts">
	// A stray `;` between class members prints nothing, so its line is no blank line: none is
	// printed where the author wrote none.

	// between two members
	class K {
		a() {}
		;
		b() {}
	}
	class L {
		static {}
		;
		a = 1;
	}

	// ahead of a comment that leads the next member
	class A {
		a() {}
		;
		// c1
		b() {}
	}
	class B {
		a = 1;
		;
		/* c2 */
		b = 2;
	}

	// ahead of a comment that ends the class
	class C {
		a = 1;
		;
		// c3
	}
	class D {
		static {}
		;
		/* c4 */
	}

	// the same below a comment the member carries
	class E {
		a = 1; // c5
		;
		// c6
	}
	class F {
		a() {} // c7
		;
		// c8
		b() {}
	}

	// two `;`s below a comment, the first the property's own
	class G {
		a = 1
		// c9
		;
		;
		// c10
	}

	// CONTROL: the `;` that ends the property, alone on its line
	class H {
		a = 1
		;
		// c11
	}

	// CONTROL: a blank the author did write
	class I {
		a = 1;
		;

		// c12
	}
	class J {
		a() {}

		;
		b() {}
	}

	// one ahead of the property's own `;`, with a second `;` below it
	class M {
		a = 1 // c13

		;
		;
		b = 2;
	}
</script>
