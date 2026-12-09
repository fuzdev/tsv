<script lang="ts">
	async function f() {
		for await (const x of a, b) {
			void x;
		}
	}
</script>
