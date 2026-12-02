<!-- the line up to the key's `(` at 100: the pattern stays whole -->
{#each items as { a, b, dddddddddddddddddddddddddddddddddddddd }, index (a ?? index)}
	{a}
{/each}

<!-- at 101: the pattern breaks, and each block comment keeps its entry -->
{#each items as { a, b, ddddddddddddddddddddddddddddddddddddddd }, index (a ?? index)}
	{a}
{/each}

{#each items as [a, b, ddddddddddddddddddddddddddddddddddddddddddddddddddd], index}
	{a}
{/each}

<!-- a comment in a default, a rename and a nested pattern -->
{#each items as { a = 1, b: c, d: { e, f }, ggggggggggggggggggggggggggg }}
	{a}
{/each}

<!-- a pattern a `//` breaks: the key opens only where it does not fit -->
{#each items as { a, b }, index (a ?? index)}
	{a}
{/each}

{#each items as { a, b }, index (a ?? eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee ?? index)}
	{a}
{/each}
