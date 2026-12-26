<!-- An own-line `//` ahead of a call: the head stays on the `=` line while it fits, and the `=`
breaks when it does not -->
{#if a}
	<!-- head line at 100 -->
	{@const v1aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = x
		// c
		.a()}
	<!-- head line at 101 -->
	{@const v2aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		x
			// c
			.a()}
	<!-- head line at 100 -->
	{@const v3aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa = await x
		// c
		.a()}
	<!-- head line at 101 -->
	{@const v4aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
		await x
			// c
			.a()}
	{b}
{/if}
