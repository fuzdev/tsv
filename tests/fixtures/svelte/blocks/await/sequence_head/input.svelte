{#await (a, b)}
	<p>text1</p>
{:then value}
	<p>{value}</p>
{:catch error}
	<p>{error}</p>
{/await}

{#await (a, b) then value}
	<p>{value}</p>
{/await}

{#await (a, b) catch error}
	<p>{error}</p>
{/await}

{#await (a, b, c) then [x, y]}
	<p>{x}{y}</p>
{/await}

{#await (a, () => b) then}
	<p>text1</p>
{/await}

{#await (a /* c */, b) then value}
	<p>{value}</p>
{/await}
