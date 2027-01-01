<script lang="ts">
	a =
		(x = {}) =>
		(y) => ({
			fn() {
				b = (c) => d;
				fn1(() => e);
			}
		});
	a =
		(x = {}) =>
		(y) => ({
			fn: function () {
				b = (c) => d;
			}
		});
	a =
		(x = {}) =>
		(y) => [
			class {
				fn() {
					b = (c) => d;
				}
				p = (c) => d;
			}
		];
	const fn2 =
		(x: A): B =>
		(y) =>
		() => {
			const b = (c) => d;
		};
</script>
