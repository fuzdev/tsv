<!-- a block comment ending the comma's line stays there when the pattern breaks, and the next
entry goes below -->
{#each items as { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccc }}
	{a}
{/each}

{#each items as [aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccc]}
	{a}
{/each}

<!-- a pattern nested in a default -->
{#each items as { a = [aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccc] }}
	{a}
{/each}

<!-- contrast - ahead of a hole the comment slides to the next entry -->
{#each items as [aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, , bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccc]}
	{a}
{/each}

<!-- contrast - a pattern that fits prints on one line -->
{#each items as { a, b }}
	{a}
{/each}
