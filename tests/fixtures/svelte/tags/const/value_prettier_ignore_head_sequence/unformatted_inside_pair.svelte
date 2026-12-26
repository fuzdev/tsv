{#if cond}
	<!-- a sequence an own-line directive freezes keeps the pair it needs after the `=` -->
	{@const aaa = (
		// prettier-ignore
		bbb  +  ccc,   ddd)}

	<!-- an own-line block comment behaves identically -->
	{@const eee = (
		/* prettier-ignore */
		fff  +  ggg,   hhh)}
{/if}
