<script>
	let { rows, promise, a, b, c, d, e, f, x, y } = $props();
</script>

<!-- an array default holding a `<` and, behind it, a `>` -->
{#each rows as { cells = [(a < b), (c > (d, e))] }}{cells}{/each}
{#each rows as [cells = [(a < b), (c > (d, e))]]}{cells}{/each}
{#each rows as { cells = [(a < b), (v) => v, (c > (d, e))] }}{cells}{/each}
{#each rows as { cells = { k: [(a < b), (c > (d, e))] } }}{cells}{/each}

<!-- in an `{#await}` binding -->
{#await promise then { cells = [(a < b), (c > (d, e))] }}{cells}{/await}
{#await promise catch [cells = [(a < b), (c > (d, e))]]}{cells}{/await}

<!-- ahead of an arrow function's block body -->
{#each rows as { cells = [(a < b), () => {
	return (x, y);
}, (c > (d, e))] }}
	{cells}
{/each}

<!-- a number that heads a chain -->
{#each rows as { cells = [(a < b), c > (1).toFixed()] }}{cells}{/each}
