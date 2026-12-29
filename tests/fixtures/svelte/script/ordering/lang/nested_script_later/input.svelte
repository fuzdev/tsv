<script module>
	const b = 2;
</script>

<script lang="ts">
	let a = 1;
</script>

<svelte:head>
	<script lang="js">
		const c = 3;
	</script>
</svelte:head>

<div>{a}</div>

<style>
	div {
		color: red;
	}
</style>
