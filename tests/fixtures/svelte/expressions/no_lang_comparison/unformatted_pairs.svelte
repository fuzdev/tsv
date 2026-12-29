<script>
	let { a, b, c, d, e, fn } = $props();
</script>

<!-- two comparisons in one list -->
{fn((a < b), (c > (d, e)))}
{fn((a < b), (c > d))}
{fn((a < (b | c)), (d > e))}
{fn(a < (b, c), d > e)}
{fn(a < ((b) => c), d > e)}
{fn(a < fn(b), c > (d, e))}
{fn((a < b), () => c, (d > (d, e)))}
{[(a < b), (c > (d, e))]}

<!-- one comparison chain -->
{(a < b) > c}
{(a < b) > (d, e)}
{(a < (b | c)) > d}
{(a?.b < c) > d}
{(new a() < b) > c}

{#if fn((a < b), (c > (d, e)))}
	{a}
{:else if (a < b) > c}
	{b}
{/if}

{#key fn((a < b), (c > (d, e)))}
	{a}
{/key}

{#each fn((a < b), (c > (d, e))) as item (fn((item < b), (c > (d, e))))}
	{@const x = fn((item < b), (c > (d, e)))}
	{x}
{/each}

{#await fn((a < b), (c > (d, e))) then value}
	{value}
{/await}

{@html fn((a < b), (c > (d, e)))}

<button
	title="{fn((a < b), (c > (d, e)))} of {a}"
	disabled={fn((a < b), (c > (d, e)))}
	class:active={(a < b) > c}
	style:width={fn((a < b), (c > (d, e)))}
	onclick={() => fn((a < b), (c > (d, e)))}
	{...fn((a < b), (c > (d, e)))}
>
	{a}
</button>
