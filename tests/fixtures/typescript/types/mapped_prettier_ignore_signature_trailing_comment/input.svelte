<script lang="ts">
	// a comment on its own line after the frozen member keeps that line, as it does after a
	// formatted one
	type A = {
		// prettier-ignore
		[K   in   keyof T]:   V;
		// c1
	};

	// and the author's blank line above it
	type B = {
		// prettier-ignore
		[K   in   keyof T]:   V;

		// c2
	};

	// a block answers the same way
	type C = {
		// prettier-ignore
		[K   in   keyof T]:   V;
		/* c3 */
	};
	type D = {
		/* prettier-ignore */
		[K   in   keyof T]:   V;

		/* c4
c5 */
	};

	// a run keeps its lines and its blanks
	type E = {
		// prettier-ignore
		[K   in   keyof T]?:   V; // c6

		// c7
		// c8

		/* c9 */ /* c10 */
	};

	// a multi-line member
	type F = {
		// prettier-ignore
		[K in keyof T]: {
			a:   1;
		};

		// c11
	};

	// controls: a comment on the member's line trails it
	type G = {
		// prettier-ignore
		[K   in   keyof T]:   V; // c12
	};
	type H = {
		// prettier-ignore
		[K   in   keyof T]:   V /* c13 */;
	};

	// controls: the frozen member of a type literal, an interface and a class
	type I = {
		// prettier-ignore
		a:   V;

		// c14
	};
	interface J {
		// prettier-ignore
		a:   V;

		/* c15 */
	}
	class K {
		// prettier-ignore
		a:   V;

		// c16
	}
</script>
