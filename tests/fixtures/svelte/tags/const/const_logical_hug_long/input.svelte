<script lang="ts">
	type T = object;
</script>

<!-- `??` hugs an object: the `=` line ends at the hugged `{` and fits (100 chars) -->
{#each items as item}
	{@const a = item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? {
		b: item.b,
		c: item.c
	}}
	{a}
{/each}

<!-- one char over (101 chars): break after `=`, the object still hugs its operand -->
{#each items as item}
	{@const a =
		item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? {
			b: item.b,
			c: item.c
		}}
	{a}
{/each}

<!-- `&&` hugs an array (100 chars) -->
{#each items as item}
	{@const a = item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa && [
		item.bbbbbbbbbbbbbbbb,
		item.cccccccccccccccc
	]}
	{a}
{/each}

<!-- `&&` hugs an array (101 chars) -->
{#each items as item}
	{@const a =
		item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa && [
			item.bbbbbbbbbbbbbbbb,
			item.cccccccccccccccc
		]}
	{a}
{/each}

<!-- `||` hugs an object at every link (100 chars) -->
{#each items as item}
	{@const a = item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa || {
		b: item.b
	} || { c: item.c }}
	{a}
{/each}

<!-- `||` hugs an object at every link (101 chars) -->
{#each items as item}
	{@const a =
		item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa || {
			b: item.b
		} || { c: item.c }}
	{a}
{/each}

<!-- a block comment ahead of the hugged object (100 chars) -->
{#each items as item}
	{@const a = item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? /* c */ {
		b: item.b,
		c: item.c
	}}
	{a}
{/each}

<!-- a block comment ahead of the hugged object (101 chars) -->
{#each items as item}
	{@const a =
		item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? /* c */ {
			b: item.b,
			c: item.c
		}}
	{a}
{/each}

<!-- a type-annotated binding (100 chars) -->
{#each items as item}
	{@const a: T = item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? {
		b: item.b,
		c: item.c
	}}
	{a}
{/each}

<!-- a type-annotated binding (101 chars) -->
{#each items as item}
	{@const a: T =
		item.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ?? {
			b: item.b,
			c: item.c
		}}
	{a}
{/each}

<!-- a short operand: the expanded object hugs on the `=` line -->
{#each items as item}
	{@const a = item.a ?? {
		b: item.b,
		c: item.c
	}}
	{a}
{/each}
