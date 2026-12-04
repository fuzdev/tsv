<script lang="ts">
	let a: number[] = [];
	let b: number[] = [];
	let xs: unknown;
</script>

<!-- trailing a logical iterable, ahead of the binding's `as` -->
{#each a ?? b /* c */ as item}
	<div>{item}</div>
{/each}

<!-- the same, behind an assertion the expression goes on past -->
{#each (xs as number[]) ?? [] /* c */ as item}
	<div>{item}</div>
{/each}

<!-- an operator that binds tighter than `as`: both parsers attach alike -->
{#each a + b /* c */ as item}
	<div>{item}</div>
{/each}
