<!-- an array of two or more arrays, each with two or more elements, breaks one per line -->
{#each [
	[0, 0],
	[6, 0]
] as [a, b]}
	<p>{a}</p>
{/each}

{#if [
	[0, 0],
	[6, 0]
]}
	<p>text1</p>
{:else if [
	[0, 0],
	[6, 0]
]}
	<p>text2</p>
{/if}

<!-- so does an array of objects -->
{#each [
	{ a: 1, b: 2 },
	{ a: 3, b: 4 }
] as x}
	<p>{x}</p>
{/each}

{#key [
	{ a: 1, b: 2 },
	{ a: 3, b: 4 }
]}
	<p>text</p>
{/key}

<!-- as an argument, and as an `{#each}` key -->
{#await fn([
	[0, 0],
	[6, 0]
]) then x}
	<p>{x}</p>
{/await}

{#each items as x ([
	[a, b],
	[c, d]
])}
	<p>{x}</p>
{/each}

<!-- control: one element, or elements of one entry, stay on the line -->
{#each [[0, 0]] as [a, b]}
	<p>{a}</p>
{/each}

{#each [{ a: 1 }, { a: 2 }] as x}
	<p>{x}</p>
{/each}

<!-- control: the same array in an expression tag breaks in both formatters -->
{[
	[0, 0],
	[6, 0]
]}
