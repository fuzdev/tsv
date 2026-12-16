{#each (a, b) as item}
	<p>{item}</p>
{/each}

{#each (a, b, c) as item, i (item)}
	<p>{i}</p>
{/each}

{#each (a, b) as [x, y]}
	<p>{x}{y}</p>
{:else}
	<p>text1</p>
{/each}

{#each ((a = 1), b) as { x }}
	<p>{x}</p>
{/each}

{#each (a /* c */, b) as item}
	<p>{item}</p>
{/each}

<!-- no `as`: the comma separates the index -->
{#each a, b}
	<p>{b}</p>
{/each}

{#each items, i (key)}
	<p>{i}</p>
{/each}
