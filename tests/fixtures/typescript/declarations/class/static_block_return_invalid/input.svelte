<script lang="ts">
	// A class static block is `[~Return]`: its statement list derives no `return`.
	// A function-like scope inside it takes `return` again.
	class C {
		static {
			function f() {
				return 1;
			}
			const g = () => {
				return 2;
			};
			const o = {
				m() {
					return 3;
				}
			};
			class D {
				m() {
					return 4;
				}
			}
		}
	}
</script>
