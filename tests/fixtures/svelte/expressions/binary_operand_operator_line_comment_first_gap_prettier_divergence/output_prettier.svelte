<p>
	{a ?? // c
		b ??
		d}
</p>
<p>
	{a ??
		b ?? // c
		d}
</p>
<p>
	{a ?? [1]} // c
</p>
<p>
	{a &&
		// c
		b}
</p>
<div
	data-attr={a || // c
		b ||
		d}
></div>
{#if a ?? [1]} // c
	<p></p>
{/if}
