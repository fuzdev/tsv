<script lang="ts">
	// a directive ahead of the `;` that ends a class property freezes the next member

	class A {
		a = 1;
		// prettier-ignore
		[b]  =  2;
	}

	// the property above it frozen too
	class B {
		// prettier-ignore
		a  =  1;
		// prettier-ignore
		[b]  =  2;
	}

	// each kind of property
	class C {
		static a = 1;
		// prettier-ignore
		[b]  =  2;
		#c = 1;
		// prettier-ignore
		[d]  =  2;
		declare e: 1;
		// prettier-ignore
		[f]  =  2;
		accessor g = 1;
		// prettier-ignore
		[h]  =  2;
		i;
		// prettier-ignore
		[j]  =  2;
	}

	// a method below, and a `;` on a line of its own
	class D {
		a = 1;
		// prettier-ignore
		*b( ) { }
		c = 1;
		// prettier-ignore
		d  =  2;
	}

	// the block spelling
	class E {
		a = 1;
		/* prettier-ignore */
		[b]  =  2;
	}

	// a blank line on either side of the directive
	class F {
		a = 1;

		// prettier-ignore
		[b]  =  2;
	}
	class G {
		// prettier-ignore
		a  =  1;

		// prettier-ignore
		[b]  =  2;
	}
	class H {
		a = 1;
		// prettier-ignore

		[b]  =  2;
	}

	// a comment beside the directive
	class I {
		a = 1;
		// prettier-ignore
		// c1
		[b]  =  2;
	}
	class J {
		// prettier-ignore
		a  =  1;
		// c2
		// prettier-ignore
		[b]  =  2;
	}

	// a frozen value above it
	class N {
		a =
			// prettier-ignore
			b  +  c;
		// prettier-ignore
		[d]  =  2;
	}

	// at the end of the class
	class K {
		// prettier-ignore
		a  =  1;

		// prettier-ignore
	}

	// control: the separator of an interface member belongs to the member, and a `;` the author
	// wrote on the property's line comes ahead of the directive
	interface L {
		a: 1;
		// prettier-ignore
		[b]: 2;
	}
	class M {
		a = 1;
		// prettier-ignore
		[b]  =  2;
	}
</script>
