<!-- a block comment leading the key: flat at 100, opened with the key at 101 -->
{#each items as item (/* c */ item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? item.b)}
	{item}
{/each}

{#each items as item (
	/* c */ item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? item.b
)}
	{item}
{/each}

<!-- a block comment trailing it -->
{#each items as item (
	item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? item.b /* c */
)}
	{item}
{/each}

<!-- a block comment between its operands -->
{#each items as item (
	item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? /* c */ item.b
)}
	{item}
{/each}

<!-- a `//` after the `(` keeps that line; the operands sit flush below it -->
{#each items as item (// c
	item.aaaaaaaaaaaaaaaaaaaaaaaaaaaa ??
	item.bbbbbbbbbbbbbbbbbbbbbbbbbbbb ??
	item.cccccccccccccccccccccccccccc
)}
	{item}
{/each}

<!-- a `//` on its own line -->
{#each items as item (
	// c
	item.aaaaaaaaaaaaaaaaaaaaaaaaaaaa ??
	item.bbbbbbbbbbbbbbbbbbbbbbbbbbbb ??
	item.cccccccccccccccccccccccccccc
)}
	{item}
{/each}

<!-- a `//` after the key opens the parens at any width, a call key included -->
{#each items as item (
	item.a // c
)}
	{item}
{/each}

{#each items as item (
	item.aaaaaaaaaaaaaaaaaaaaaaaaaaaa ??
	item.bbbbbbbbbbbbbbbbbbbbbbbbbbbb ??
	item.cccccccccccccccccccccccccccc // c
)}
	{item}
{/each}

{#each items as item (
	fn(item) // c
)}
	{item}
{/each}

<!-- a literal the author opened, and a call too long for its own line -->
{#each items as item (
	{
		a: 1
	} // c
)}
	{item}
{/each}

{#each items as item (
	[item.a] // c
)}
	{item}
{/each}

{#each items as item (
	fn(
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccccc
	) // c
)}
	{item}
{/each}

<!-- a `//` ahead of a call key, and one on either side of it -->
{#each items as item (// c
	fn(item)
)}
	{item}
{/each}

{#each items as item (// c1
	fn(item) // c2
)}
	{item}
{/each}

<!-- a block with the key on the line below it, a call key included -->
{#each items as item (
	/* c */
	item.a
)}
	{item}
{/each}

{#each items as item (
	/* c */
	fn(item)
)}
	{item}
{/each}

<!-- a block glued behind the `(` with the key below keeps the `(` line, as a `//` does -->
{#each items as item (/* c */
	item.a
)}
	{item}
{/each}

{#each items as item (/* c */
	fn(item)
)}
	{item}
{/each}

<!-- a multi-line block on either side -->
{#each items as item (
	/*
	 * c
	 */ item.a
)}
	{item}
{/each}

{#each items as item (
	/*
	 * c
	 */ fn(item)
)}
	{item}
{/each}

{#each items as item (
	fn(item) /*
	 * c
	 */
)}
	{item}
{/each}

<!-- control: a single-line block leaves a call key its hug -->
{#each items as item (/* c1 */ fn(
	aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
) /* c2 */)}
	{item}
{/each}

<!-- a `//` between the operands -->
{#each items as item (
	item.a ?? // c
	item.b
)}
	{item}
{/each}

<!-- a `//` inside a redundant pair flushes inside the key -->
{#each items as item (
	item.a || item.b // c
)}
	{item}
{/each}

<!-- a run of `//` -->
{#each items as item (
	item.a // c1
	// c2
)}
	{item}
{/each}

<!-- behind a glued tag at the root the head may not wrap, and only the comment breaks it -->
{a}{#each items as item (item.a // c
)}
	{item}
{/each}

{a}{#each items as item (// c
	item.a
)}
	{item}
{/each}

<!-- a frozen key keeps its own line -->
{#each items as item (
	// prettier-ignore
	item.a  ??  item.b
)}
	{item}
{/each}
