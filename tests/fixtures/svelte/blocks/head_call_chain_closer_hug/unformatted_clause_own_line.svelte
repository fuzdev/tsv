<script lang="ts">
	let q;
</script>

<!-- A chain of calls that keeps its calls on one line and breaks inside the last call's
	arguments ends on their closer at the tag's indent: the clause and the `}` continue it -->
{#each a.b().map((x) => {
	return x;
})
as y}
	<p>{y}</p>
{/each}

{#each Array.from({ length: a }).map((_, i) => {
	return i;
})
as y, i (y)}
	<p>{y}</p>
{/each}

{#each a?.b()?.map((x) => {
	return x;
})
as { c, d }}
	<p>{c}</p>
{/each}

{#if !a.b().some((x) => {
	return x;
})
}
	<p>text1</p>
{:else if new A().b((x) => {
	return x;
})
}
	<p>text2</p>
{/if}

{#key a.b().c((x) => {
	return x;
}, 1)
}
	<p>text</p>
{/key}

{#await a.b().then((x) => {
	return x;
})
then y}
	<p>{y}</p>
{/await}

{#await a.b().then((x) => {
	return x;
})
}
	<p>text1</p>
{:then y}
	<p>{y}</p>
{/await}

<!-- read through `await`, a cast and a non-null assertion -->
{#if await a.b().c((x) => {
	return x;
})
}
	<p>text</p>
{/if}

{#key <T>a.b().c((x) => {
	return x;
})
}
	<p>text</p>
{/key}

{#each a.b().map((x) => {
	return x;
})!
as y}
	<p>{y}</p>
{/each}

<!-- control: a callee with no call in it -->
{#each a.b.map((x) => {
	return x;
}) as y}
	<p>{y}</p>
{/each}

<!-- a head in an indented position reads its own indent -->
<div>
	{#each a.b().map((x) => {
		return x;
	})
	as y}
		<p>{y}</p>
	{/each}
</div>
