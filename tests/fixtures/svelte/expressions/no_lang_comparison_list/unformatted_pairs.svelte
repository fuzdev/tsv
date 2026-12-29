<script>
	let { a, b, c, d, e, f, g, fn, x, y } = $props();
</script>

<!-- an arrow function's block body behind a comparison -->
<button
	onclick={fn(
		(a < b),
		() => {
			return (x, y);
		},
		(e > (f, g))
	)}
>
	{a}
</button>
{fn(
	(a < b),
	() => {
		return (x, y);
	},
	(e > (f, g))
)}

{#snippet row(
	h = [
		(a < b),
		() => {
			c(d);
		},
		(e > (f, g))
	]
)}
	{h}
{/snippet}

<!-- a number that heads a chain -->
{fn(a < b, c > (1).toFixed())}
{fn(a << (1).toFixed(), c > (d, e))}
{a < b && c > (1).toFixed()}
{a < b ? c > (1).toFixed() : d}
