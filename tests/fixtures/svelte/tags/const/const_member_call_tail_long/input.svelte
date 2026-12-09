{#if cond}
	<!-- A member read off a call with arguments: 100 chars stays inline -->
	{@const a1 = aaaaaaa.bbbbbbb(c).qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	<!-- 101 chars - breaks after the `=` -->
	{@const a2 =
		aaaaaaa.bbbbbbb(c).qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	<!-- the line after the `=` at 100 chars -->
	{@const a3 =
		aaaaaaa.bbbbbbb(c).qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	<!-- 101 chars - the call's arguments break too -->
	{@const a4 =
		aaaaaaa.bbbbbbb(
			c
		).qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	{a1}{a2}{a3}{a4}
{/if}
