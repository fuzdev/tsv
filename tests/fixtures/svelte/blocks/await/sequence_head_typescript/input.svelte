<script lang="ts">
	let a: Promise<number>, b: Promise<number>;
</script>

{#await (a, b as Promise<number>) then value}
	<p>{value}</p>
{/await}

{#await (a, b) catch error}
	<p>{error}</p>
{/await}
