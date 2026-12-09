<script lang="ts">
	async function f() {
		function g() {
			for await (const x of a) {
			}
		}
	}
</script>
