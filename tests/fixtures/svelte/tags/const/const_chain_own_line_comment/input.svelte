<!-- An own-line `//` ahead of a call breaks the chain, and the head stays on the `=` line -->
{#if a}
	{@const v1 = x
		// c
		.a()}
	{@const v2 = await x
		// c
		.a()}
	{@const v3 = !x
		// c
		.a()}
	{v1}
{/if}
