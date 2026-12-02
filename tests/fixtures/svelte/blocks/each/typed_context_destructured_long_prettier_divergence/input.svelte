<script lang="ts">
	let a;
</script>

<!-- the whole head at 100: flat -->
{#each items as { a, b }: T, index (a ?? ccccccccccccccccccccccccccccccccccccccccccccccccccccccccc)}
	{a}
{/each}

<!-- at 101: the key's parens open first -->
{#each items as { a, b }: T, index (
	a ?? cccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
)}
	{a}
{/each}

<!-- the line up to the key's `(` at 100, then 101: the pattern breaks, its type after the `}` -->
{#each items as { a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb }: T, index (
	a
)}
	{a}
{/each}

{#each items as {
	a,
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
}: T, index (a)}
	{a}
{/each}

<!-- no key -->
{#each items as [
	a,
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
]: T[]}
	{a}
{/each}

<!-- a type literal stays whole where it fits after the broken pattern -->
{#each items as {
	a,
	bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
}: { a: string; b: number }, index}
	{a}
{/each}

<!-- a cast key -->
{#each items as { a, b }: T, index (
	a ?? (ccccccccccccccccccccccccccccccc.ddddddddddddddddddddddddddd as EEEEEEEEE)
)}
	{a}
{/each}

{#each items as { a, b }: T, index (
	aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.ddddddddddddddddddddddddddd as EEEEEEEEE
)}
	{a}
{/each}

<!-- a lone shorthand -->
{#each fn(
	c,
	d
) as { aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }: T, index (index)}
	{a}
{/each}

<!-- control: a typed pattern of two bare entries opens before a head ending on its closer -->
{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee) as [
	name,
	value
]: [string, number]}
	{name}
{/each}

<!-- with a plain key too -->
{#each Object.entries(page.data.session.user.eeeeeeeeeeeeeeeeeeeeeeeeee) as [
	name,
	value
]: [string, number] (name)}
	{name}
{/each}

<!-- a non-null key waits for a head ending on its own closer, as its member chain does -->
{#each data.organizations.filter(
	(o) => o.eeeeeeeeeeeeeeeeeeeeee
) as organization (organization!.id)}
	{organization}
{/each}
