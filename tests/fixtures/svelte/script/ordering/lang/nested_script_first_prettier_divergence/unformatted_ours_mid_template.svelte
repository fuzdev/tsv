<svelte:head>
	<script lang="ts">
		const c = 3;
	</script>
</svelte:head>

<script lang="js">
	let a = 1;
</script>

<div>{a as number}</div>

<style>
	div {
		color: red;
	}
</style>
