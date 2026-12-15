<!-- A block comment on a callback body's `{` line, the first statement on the next line: the
comment moves to its own line above the statement, as in `<script>`. -->
{#if fn(() => {
	/* c */
	return a;
})}
	x
{/if}

<!-- A function callback. -->
{#if fn(function () {
	/* c */
	return a;
})}
	x
{/if}

<!-- `{#each}`, `{#await}` and `{#key}` heads. -->
{#each fn(() => {
	/* c */
	return a;
}) as item}
	{item}
{/each}

{#await fn(() => {
	/* c */
	return a;
})}
	x
{/await}

{#key fn(() => {
	/* c */
	return a;
})}
	x
{/key}

<!-- Two comments on their own line keep it. -->
{#if fn(() => {
	/* c1 */ /* c2 */
	return a;
})}
	x
{/if}
