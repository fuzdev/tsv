<script>
	let { a, b, c, fn } = $props();
</script>

{(a < b) > /[}]/.c}
{fn((a < b) > /`/)}
{`${(a < b) > /}/}`}

{#if (a < b) > /}/}
	{c}
{/if}

{#each fn((a < b) > /[)]/) as item (fn((item < b) > /[)]/))}
	{item}
{/each}

{#snippet s({ d = `${(a < b) > /}/}` })}
	{d}
{/snippet}

<p title="{(a < b) > /["}]/} of {c}" class:d={(a < b) > /}/} {...fn((a < b) > /}/)}></p>
