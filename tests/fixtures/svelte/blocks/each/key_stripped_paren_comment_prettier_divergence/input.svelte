<!-- a call key: the pair is kept around the `//` -->
{#each items as item (fn(
	(a) =>
		a ||
		(
			b // c
		)
))}
	{item}
{/each}

<!-- under a prefix operator -->
{#each items as item (!fn(
	(a) =>
		a ||
		(
			b // c
		)
))}
	{item}
{/each}

<!-- control: a same-line block leaves the call its hug, and the pair strips -->
{#each items as item (fn((a) => a || b /* c */))}
	{item}
{/each}

<!-- control: an own-line block strips with the pair, and lands behind the call -->
{#each items as item (fn((a) => a || b) /* c */)}
	{item}
{/each}

<!-- control: a list whose own break flushes the `//` strips the pair -->
{#each items as item ([
	a || b // c
])}
	{item}
{/each}

<!-- control: a key that opens its parens takes the `//` behind it, and the pair strips -->
{#each items as item (
	a || b // c
)}
	{item}
{/each}
