<!-- a comment in a pair the output drops waits for the line's end, so a block behind the comma
leads the next entry -->
{#each items as {
	a = (x + (y // c1
	)) * z, /* c2 */
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccccccc,
	dddddddddddddddddddddddddddddd
}}
	{a}
{/each}

{#each items as {
	a = (x + (y
		/* c1 */
	)) * z, /* c2 */
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccccccc,
	dddddddddddddddddddddddddddddd
}}
	{a}
{/each}

{#each items as [
	a = (x + (y // c1
	)) * z, /* c2 */
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccccccc,
	dddddddddddddddddddddddddddddd
]}
	{a}
{/each}

<!-- contrast - a pair the output keeps prints the comment inside, and the block stays on the
comma's line -->
{#each items as {
	a = f(x + y
		/* c1 */
	), /* c2 */
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccccccc,
	dddddddddddddddddddddddddddddd
}}
	{a}
{/each}
