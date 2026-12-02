<!-- the pattern breaks before a call in a default does, at 100 then 101 -->
{#each items as { a, b = fn(c, d), eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee }}
	{a}
{/each}

{#each items as {
	a,
	b = fn(c, d),
	eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee
}}
	{a}
{/each}

<!-- a chain, a binary and an arrow -->
{#each items as {
	a = (b * 2).fn(c),
	d = e / (f * f),
	g = (h) => h,
	iiiiiiiiiiiiiiiiiiiiii
}, index (a)}
	{a}
{/each}

<!-- a default too long for its own line breaks inside it -->
{#each items as {
	a,
	b = fn(
		cccccccccccccccccccccccccccccc,
		dddddddddddddddddddddddddddddd,
		eeeeeeeeeeeeeeeeeeeeeeeeeeeeee
	)
}}
	{a}
{/each}

<!-- a lone entry opens ahead of the call in its default, and the call breaks only where it must -->
{#each items as {
	a = fn(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccc)
}}
	{a}
{/each}

{#each items as {
	a = fn(
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccccccccccccccccccc
	)
}}
	{a}
{/each}

<!-- a lone element does not: the call breaks in its shut brackets -->
{#each items as [a = fn(
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccccccc
)]}
	{a}
{/each}

<!-- a default with a forced break of its own opens nothing around it -->
{#each items as { a = () => {
	b();
}, c }}
	{a}
{/each}

<!-- behind a head call, a plain key after such a default still opens where it must -->
{#each fn(a) as { a = () => {
	b();
} }, i (
	item.vvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvv
)}
	{a}
{/each}
