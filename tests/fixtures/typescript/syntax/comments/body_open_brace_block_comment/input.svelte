<script lang="ts">
	// a block comment on the `{` line leads the first member on its own line, in both
	// formatters: interface, class, enum, block and namespace bodies, and a mapped type
	// written expanded
	interface I {
		/* c1 */
		a: A;
	}
	class K {
		/* c2 */
		a = 1;
	}
	enum E {
		/* c3 */
		A
	}
	function f() {
		/* c4 */
		g();
	}
	namespace N {
		/* c5 */
		export const a = 1;
	}
	type M = {
		/* c6 */
		[K in T]: V;
	};
</script>
