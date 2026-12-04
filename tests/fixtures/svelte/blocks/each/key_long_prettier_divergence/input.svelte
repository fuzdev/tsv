<!-- key head at 100: stays flat, only the body expands -->
{#each items as item (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb && cccccccc)}
	{item}
{/each}

<!-- key head at 101: the key opens its parens, its `)` at base and `}` after it -->
{#each items as item (
	aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb && ccccccccc
)}
	{item}
{/each}

<!-- member chain: opens its parens, the chain inside -->
{#each items as item (
	item
		.filter((x) => x.aaaaaaaaaaaaaaaaaaaa)
		.map((x) => x.bbbbbbbbbbbbbbbbbbbbbb)
		.filter((x) => x.cccccccccccccccccccc)
)}
	{item}
{/each}

<!-- single call whose args wrap: its `)` already dedents to base, so `))}` hugs -->
{#each items as item (fn0000(
	aaaaaaaaaaaaaaaaaaaaaaaaaa,
	bbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccc
))}
	{item}
{/each}

<!-- the opened line at 100, then at 101: the chain breaks, its operands flush -->
{#each items as item (
	aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa && bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb && cccccccccccccccccccc
)}
	{item}
{/each}

{#each items as item (
	aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa &&
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb &&
	ccccccccccccccccccccc
)}
	{item}
{/each}

<!-- a member chain that fits flat breaks on its groups all the same -->
{#each items as item (
	item.aaaa
		.filter((x) => x.b)
		.map((x) => x.c)
		.join('')
)}
	{item}
{/each}

<!-- an operand that breaks at any width: the operands flush, its own closer at their column -->
{#each items as item (
	item.a ??
	fn(() => {
		b();
	})
)}
	{item}
{/each}

<!-- a template literal with a line break of its own -->
{#each items as item (
	`a
${item.b}`
)}
	{item}
{/each}

<!-- an arrow -->
{#each items as item (
	(a) => aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(bbbbbbbbbbbbbbbbbbbbbbbbb, ccccccccccccc)
)}
	{item}
{/each}

<!-- a conditional -->
{#each items as item (
	a ? bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb : c
)}
	{item}
{/each}

{#each items as item (
	a
		? bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		: cccccccccccccccccccccccccccccccccccccccccccccccccc
)}
	{item}
{/each}

<!-- a key with no break of its own, and the index -->
{#each items as item, index (
	item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
)}
	{item}
{/each}

{#each items as item, index (
	`${item}aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa`
)}
	{item}
{/each}

<!-- the key opens before a head expression that could break -->
{#each fn(a, b) as item, index (
	item.cccccccccccccccccccccccccccccccccccccccccccccccccccccc ?? item.d
)}
	{item}
{/each}

<!-- a key with no break of its own waits for a head ending on its own closer: at 100, then 101 -->
{#each data.organizations.filter((o) => o.eeeeeeeeeeeeeeeeeeeeee) as organization (organization.id)}
	{item}
{/each}

{#each data.organizations.filter(
	(o) => o.eeeeeeeeeeeeeeeeeeeeeee
) as organization (organization.id)}
	{item}
{/each}

{#each data.organizations.filter(
	(organization) => organization.enabled
) as organization (organization.id)}
	{item}
{/each}

<!-- control: a key with a call in it, or a comment in the clause, opens first -->
{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee) as item (
	item[key(item)]
)}
	{name}
{/each}

{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee) as {
	name,
	value
}, i (/* c */ name)}
	{name}
{/each}

<!-- control: a plain key behind a pattern of more than two entries: the pattern opens, the head
	expression whole -->
{#each items.filter((item) => item.visible && item.published) as {
	id,
	title,
	description,
	author
} (id)}
	{title}
{/each}

<!-- the line up to the key's `(` at 100: the head expression stays whole -->
{#each fn(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) as item, index (
	item.c ?? index
)}
	{item}
{/each}

<!-- at 101: the head expression breaks -->
{#each fn(
	a,
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
) as item, index (item.c ?? index)}
	{item}
{/each}

<!-- an operand that ends on its own closer opens the parens all the same -->
{#each items as item (
	a && { b: 1, cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc }
)}
	{item}
{/each}

<!-- the other hugging keys: `new`, `await`, an array -->
{#each items as item (new A(
	aaaaaaaaaaaaaaaaaaaaaaaaaa,
	bbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccc
))}
	{item}
{/each}

{#each items as item (await fn(
	aaaaaaaaaaaaaaaaaaaaaaaaaa,
	bbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccc
))}
	{item}
{/each}

{#each items as item ([
	aaaaaaaaaaaaaaaaaaaaaaaaaa,
	bbbbbbbbbbbbbbbbbbbbbbbbbb,
	cccccccccccccccccccccccccc
])}
	{item}
{/each}

<!-- degenerate no-`as` form: the key is part of the head expression, so the ONE
	dangling closer is the tag's `}` and the key's `)` stays glued -->
{#each items, i (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa &&
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb &&
	ccccccccccccc)
}
	{i}
{/each}
