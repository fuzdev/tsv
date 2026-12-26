<!-- An own-line `//` past which a chain calls nothing keeps its line, and the chain hangs under the
`=`, except an unwrapped one that holds a call -->
{#if a}
	{@const v1 =
		x
			// c
			.a
			.b}
	{@const v2 =
		await x
			// c
			.a
			.b}
	{@const v3 = f(k)
		// c
		.a}
	{@const v4 =
		await f(k)
			// c
			.a}
	{v1}
{/if}
