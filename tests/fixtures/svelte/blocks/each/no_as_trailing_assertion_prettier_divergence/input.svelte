<script lang="ts">
	let xs: unknown;
</script>

<!-- an arrow body that ends the head on an `as` assertion keeps a pair around the assertion -->
{#each () => (xs as A)}<p>x</p>{/each}

{#each async () => (xs as A)}<p>x</p>{/each}

{#each () => () => (xs as A)}<p>x</p>{/each}

<!-- an object literal the assertion opens on needs no pair of its own inside it -->
{#each () => ({} as A)}<p>x</p>{/each}

{#each () => ({ a: 1 } as A), i}<p>{i}</p>{/each}

<!-- an arrow in a conditional's alternate is walked as well -->
{#each c ? d : () => (xs as A)}<p>x</p>{/each}

{#each c ? d : e ? f : () => (xs as A)}<p>x</p>{/each}

{#each () => (c ? d : () => (xs as A))}<p>x</p>{/each}

<!-- the pair goes around the outermost assertion -->
{#each () => (xs as A as B)}<p>x</p>{/each}

{#each () => (xs satisfies B as A)}<p>x</p>{/each}

{#each () => (xs as const)}<p>x</p>{/each}

<!-- ahead of the index and the key -->
{#each () => (xs as A), i}<p>{i}</p>{/each}

{#each () => (xs as A), i (i)}<p>{i}</p>{/each}

<!-- a comment inside the assertion stays inside the pair -->
{#each () => (xs /* c1 */ as A)}<p>x</p>{/each}

{#each () => (xs as A /* c2 */)}<p>x</p>{/each}

{#each () => (
	xs as A // c3
)
}
	<p>x</p>
{/each}

<pre>{#each () => (xs as A)}x{/each}</pre>

<!-- a frozen head keeps the author's text, the pair included -->
{#each
	// prettier-ignore
	() => (xs  as  A)
}
	<p>x</p>
{/each}

<!-- a head that ends on `satisfies`, or on a pair or token of its own, prints as anywhere else -->
{#each () => xs satisfies A}<p>x</p>{/each}

{#each () => xs as A satisfies B}<p>x</p>{/each}

{#each c ? d : (xs as A)}<p>x</p>{/each}

{#each a ?? (xs as A)}<p>x</p>{/each}

{#each a ?? (() => xs as A)}<p>x</p>{/each}

{#each async () => await (xs as A)}<p>x</p>{/each}

{#each () => (xs as A)!}<p>x</p>{/each}

{#each () => (b = xs as A)}<p>x</p>{/each}
