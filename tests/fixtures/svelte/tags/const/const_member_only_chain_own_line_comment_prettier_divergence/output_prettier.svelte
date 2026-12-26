<!-- An own-line `//` past which a chain calls nothing keeps its line, and the chain hangs under the
`=`, except an unwrapped one that holds a call -->
{#if a}
	{@const v1 =
		// c
		x.a.b}
	{@const v2 =
		await // c
		x.a.b}
	{@const v3 =
		// c
		f(k).a}
	{@const v4 =
		await // c
		f(k).a}
	{v1}
{/if}
