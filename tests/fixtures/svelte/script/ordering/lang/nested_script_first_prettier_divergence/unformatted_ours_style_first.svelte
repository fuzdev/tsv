<style>
	div {
		color: red;
	}
</style>

<svelte:head>
	<script lang="ts">
		const c = 3;
	</script>
</svelte:head>

<div>{a as number}</div>

<script lang="js">
	let a = 1;
</script>
