<script lang="ts">
	let rows, promise;
</script>

<!-- An array default is a comma list: between an element holding a `<` and a later one holding a `>` that may close it as type arguments, the pairs print as written -->
{#each rows as { cells = [(a < b), c > (d, e)] }}{cells}{/each}
{#each rows as [cells = [a < b, (c > (d, e))]]}{cells}{/each}
{#each rows as { cells = [a < b, v => v, c > (d, e)] }}{cells}{/each}
{#each rows as { cells = [a < b, typeof (c), d > (e, f)] }}{cells}{/each}
{#each rows as { cells = [(k = a < b), c > (d, e)] }}{cells}{/each}

<!-- Nested in an array, and in an object -->
{#each rows as { cells = [[(a < b), c > (d, e)]] }}{cells}{/each}
{#each rows as { cells = { k: [(a < b), c > (d, e)] } }}{cells}{/each}

<!-- A comment beside the pair -->
{#each rows as { cells = [(a < b) /* k */, c > (d, e)] }}{cells}{/each}

<!-- In an `{#await}` binding -->
{#await promise then { cells = [(a < b), c > (d, e)] }}{cells}{/await}
{#await promise catch [cells = [(a < b), c > (d, e)]]}{cells}{/await}

<!-- Ahead of an arrow function's block body the comparison takes a pair, written or not -->
{#each rows as { cells = [
	(a < b),
	() => {
		return (x, y);
	},
	c > (d, e)
] }}
	{cells}
{/each}

<!-- Bare ahead of a `>` that closes nothing, one element to a line all the same -->
{#each rows as { cells = [
	a < b,
	() => {
		return (x, y);
	},
	c > d
] }}
	{cells}
{/each}

<!-- The pair strips where no `>` closes the list -->
{#each rows as { cells = [a < b, c] }}{cells}{/each}
