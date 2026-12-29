<!-- a block comment ending the comma's line stays there when the pattern breaks, and the next
entry goes below -->
{#each items as {
	aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
	, /* c */
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccccccc
}}
	{a}
{/each}

{#each items as [
	aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
	, /* c1 */ /* c2 */
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb /* c3 */
	, /* c4 */
	cccccccccccccccccccccccccccccc
]}
	{a}
{/each}

<!-- a pattern nested in a default -->
{#each items as {
	a = [
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
	, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc
	]
}}
	{a}
{/each}

<!-- contrast - ahead of a hole the comment slides to the next entry -->
{#each items as [
	aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
	,
	/* c */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccccccc
]}
	{a}
{/each}

<!-- contrast - a pattern that fits prints on one line -->
{#each items as { a, /* c */ b }}
	{a}
{/each}
