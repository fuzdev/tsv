<!-- keyed, the whole head at 100: flat -->
{#each items as { a, b: c, ddddddddddddddddd }, index (a ?? eeeeeeeeeeeeeeeeeeeeeeeeeeeee ?? index)}
	{a}
{/each}

<!-- at 101: the key's parens open first, pattern and key whole -->
{#each items as { a, b: c, ddddddddddddddddd }, index (
	a ?? eeeeeeeeeeeeeeeeeeeeeeeeeeeeee ?? index
)}
	{a}
{/each}

<!-- the line up to the key's `(` at 100: the pattern stays whole -->
{#each items as { a, b: c, dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd }, index (
	a ?? index
)}
	{a}
{/each}

<!-- at 101: the pattern breaks, and the key that then fits stays flat -->
{#each items as {
	a,
	b: c,
	ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
}, index (a ?? index)}
	{a}
{/each}

<!-- the key that still does not fit after the broken pattern opens its parens too -->
{#each items as {
	a,
	b: c,
	ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
}, index (
	eeeeeeeeeeeeeeeeeeeeeeeeeeeee ??
	ffffffffffffffffffffffffffffff ??
	gggggggggggggggggggggggggggggg ??
	index
)}
	{a}
{/each}

<!-- a body and an `{:else}` on the head's line expand with it -->
{#each items as {
	a,
	b: c,
	ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
}, index}
	{a}
{:else}
	{e}
{/each}

<!-- no index -->
{#each items as {
	a,
	b: c,
	dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
} (a)}
	{a}
{/each}

<!-- a call key keeps its own hug: the line up to the call at 100, then 101 -->
{#each items as { a, b: c, dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd } (fn(
	a,
	c
))}
	{a}
{/each}

{#each items as {
	a,
	b: c,
	ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
} (fn(a, c))}
	{a}
{/each}

<!-- no key: the head at 100, then 101 -->
{#each items as { a, b: c, ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd }, index}
	{a}
{/each}

{#each items as {
	a,
	b: c,
	dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
}, index}
	{a}
{/each}

<!-- no key, no index -->
{#each items as {
	a,
	b: c,
	ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
}}
	{a}
{/each}

<!-- two bare entries and no key wait for a head that ends on its own closer: at 100, then 101 -->
{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee) as [name, value], i}
	{name}
{/each}

{#each Object.entries(
	page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee
) as [name, value], i}
	{name}
{/each}

{#each data.settings.filter(
	(setting) => setting.visible && setting.category === category.idddddddd
) as { name, value }}
	{name}
{/each}

<!-- control: three entries, a rename, a default or a rest opens the pattern first -->
{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee) as [
	name,
	value,
	extra
], i}
	{name}
{/each}

{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee) as {
	name: n,
	value
}}
	{name}
{/each}

{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee) as [
	name = 1,
	value
]}
	{name}
{/each}

{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee) as {
	name,
	...rest
}}
	{name}
{/each}

{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee) as {
	name,
	value,
	extra
}}
	{name}
{/each}

<!-- the pattern breaks before a head expression that could -->
{#each fn(e, f) as { a, b: c, ddddddddddddddddddddddddddddddddddddddddddddddddddddddddd }, index (
	a ?? index
)}
	{a}
{/each}

{#each e ?? f ?? [] as {
	a,
	b: c,
	ddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
}, index}
	{a}
{/each}

{#each e.fn((f) => f.g) as {
	a,
	b: c,
	dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
}}
	{a}
{/each}

<!-- a head expression over width alone breaks, and the pattern that then fits stays whole -->
{#each fn(
	e,
	ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
) as { a, b: c }, index (a ?? index)}
	{a}
{/each}

{#each fn(e, fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff) as {
	a,
	b: c
}, index (a ?? index)}
	{a}
{/each}

<!-- a lone entry with nothing in it to break never opens: the head expression breaks -->
{#each fn(
	e,
	f
) as { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }, index (index)}
	{a}
{/each}

{#each fn(
	e,
	f
) as { ...aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }, index (index)}
	{a}
{/each}

{#each fn(
	e,
	f
) as [aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa], index (index)}
	{a}
{/each}

{#each fn(
	e,
	f
) as { b: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }, index (index)}
	{a}
{/each}

{#each fn(
	e,
	f
) as { a = bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb }, index (index)}
	{a}
{/each}

<!-- a lone shorthand or element after an identifier: the clause hangs -->
{#each items
as { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }, index}
	{a}
{/each}

{#each items
as [aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa], index}
	{a}
{/each}

<!-- and the key after it opens where it still must -->
{#each items
as { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }, index (
	a ?? index
)}
	{a}
{/each}

<!-- the key alone opens where the line up to its `(` fits -->
{#each items.b as { a }, index (
	a ?? `${bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb}${ccccccccccccccccccccccccccc}`
)}
	{a}
{/each}

<!-- an unbreakable head expression, the line up to the pattern's `{` over width -->
{#each aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
as { a, b: c }, index (a ?? index)}
	{a}
{/each}

<!-- a lone entry that holds something to break opens, ahead of what it holds -->
{#each items as { a: { bbbbbbbbbbbbbbbb, cccccccccccccccc, dddddddddddddddd, eeeeeeeeee } }, index (
	index
)}
	{a}
{/each}

{#each items as {
	a: { bbbbbbbbbbbbbbbb, cccccccccccccccc, dddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeee }
}, index (index)}
	{a}
{/each}

{#each items as {
	a: {
		bbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccc,
		dddddddddddddddddddd,
		eeeeeeeeeeeeeeeeeeeeeeeeeeeeee
	}
}, index (index)}
	{a}
{/each}

{#each items as {
	a: { b: { cccccccccccccccccccccccccccccccc, dddddddddddddddddddddddddddddddddddd } }
}, index}
	{a}
{/each}

{#each items as {
	a = [111111111111111, 222222222222222, 333333333333333, 444444444444444, 555555555555555]
}}
	{a}
{/each}

<!-- a one-element array keeps its brackets shut, the element opens in them -->
{#each items as [{
	bbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccc,
	dddddddddddddddddddd,
	eeeeeeeeeeeeeeeeeeee
}], index}
	{a}
{/each}

<!-- an array pattern -->
{#each items as [a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb], index (
	a ?? index
)}
	{a}
{/each}

{#each items as [
	a,
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
], index (a ?? index)}
	{a}
{/each}

{#each items as [
	a,
	,
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
], index}
	{a}
{/each}

<!-- nested patterns, defaults and a rest: the outer pattern breaks first -->
{#each items as {
	a,
	b: { c, d },
	e: [f, g],
	h = 1,
	k = { l: 1 },
	...mmmmmmmmmmmmmmmmmmmmmm
}, index}
	{a}
{/each}

{#each items as {
	a,
	b: {
		cccccccccccccccccc,
		dddddddddddddddddd,
		eeeeeeeeeeeeeeeeee,
		ffffffffffffffffff,
		gggggggggggggggggg,
		hhhhhhhhhhhhhhhhhh
	},
	i
}}
	{a}
{/each}

<!-- inside an inline element and beside a glued sibling -->
<span>
	{#each items as { a, b: c, ddddddddddddddddddddddddddddddddddddddddddddddddd }, index (
		a ?? index
	)}
		{a}
	{/each}
</span>

<b>g</b
>{#each items as {
	a,
	b: c,
	ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
}, index (a ?? index)}
	{a}
{/each}

<!-- each indented -->
<div>
	<div>
		{#each items as {
			a,
			b: c,
			ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd
		}, index (a ?? index)}
			{a}
		{/each}
	</div>
</div>

<!-- control: inside a whitespace-sensitive element the head stays on its line -->
<pre>{#each items as { a, b: c, dddddddddddddddddddddddddddddddddddddddddddddddddddddd }, index (a ?? index)}{a}{/each}</pre>
