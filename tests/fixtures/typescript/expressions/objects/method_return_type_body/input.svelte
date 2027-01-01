<script lang="ts">
	const a = {
		fn1(): A {
			return b;
		}
	};
	const c = {
		fn2(): void {
			b();
		}
	};
	const d = {
		get e(): A.B {
			return b;
		}
	};
	const f = { fn3(): A {} };
</script>
