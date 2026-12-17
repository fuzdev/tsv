<p>
	{a // c
		?? b ??
		d}
</p>
<p>
	{a ??
		b // c
		?? d}
</p>
<p>
	{a // c
		?? [1]}
</p>
<p>
	{a
		// c
		&& b}
</p>
<div
	data-attr={a // c
		|| b ||
		d}
></div>
{#if a // c
	?? [1]
}
	<p></p>
{/if}
