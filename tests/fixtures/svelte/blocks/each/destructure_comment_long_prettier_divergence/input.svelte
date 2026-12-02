<!-- the line up to the key's `(` at 100: the pattern stays whole -->
{#each items as { a, /* c1 */ b /* c2 */, dddddddddddddddddddddddddddddddddddddd /* c3 */ }, index (
	a ?? index
)}
	{a}
{/each}

<!-- at 101: the pattern breaks, and each block comment keeps its entry -->
{#each items as {
	a,
	/* c1 */ b /* c2 */,
	ddddddddddddddddddddddddddddddddddddddd /* c3 */
}, index (a ?? index)}
	{a}
{/each}

{#each items as [
	a /* c1 */,
	/* c2 */ b,
	ddddddddddddddddddddddddddddddddddddddddddddddddddd
], index}
	{a}
{/each}

<!-- a comment in a default, a rename and a nested pattern -->
{#each items as {
	a = /* c1 */ 1,
	b: /* c2 */ c,
	d: { e /* c3 */, f },
	ggggggggggggggggggggggggggg
}}
	{a}
{/each}

<!-- a pattern a `//` breaks: the key opens only where it does not fit -->
{#each items as {
	a, // c
	b
}, index (a ?? index)}
	{a}
{/each}

{#each items as {
	a, // c
	b
}, index (
	a ?? eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee ?? index
)}
	{a}
{/each}
