<script lang="ts">
	let xs: unknown;
</script>

<!-- an assignment as the head of an `{#each}` with no `as` prints bare -->
{#each (x = y)}<p>x</p>{/each}

{#each (x += y)}<p>x</p>{/each}

{#each (x ||= y)}<p>x</p>{/each}

{#each (a = b = c)}<p>x</p>{/each}

{#each (a.b = c)}<p>x</p>{/each}

{#each ([a] = b)}<p>x</p>{/each}

{#each ({ a } = b)}<p>x</p>{/each}

{#each (a = b ? c : d)}<p>x</p>{/each}

{#each (a = () => b)}<p>x</p>{/each}

{#each (a = f<T>)}<p>x</p>{/each}

<!-- a pair inside the value prints as anywhere else -->
{#each (a = (b, c))}<p>x</p>{/each}

<!-- ahead of the index and the key -->
{#each (a = b), i}<p>{i}</p>{/each}

{#each (a = b), i (i)}<p>{i}</p>{/each}

<!-- a value that ends on an `as` assertion keeps a pair around the assertion -->
{#each (a = b as A)}<p>x</p>{/each}

{#each (a = b = xs as A)}<p>x</p>{/each}

{#each (a = b = c = xs as A)}<p>x</p>{/each}

{#each (a ||= xs as A)}<p>x</p>{/each}

{#each (a = () => xs as A)}<p>x</p>{/each}

{#each (a = () => ({}) as A)}<p>x</p>{/each}

{#each (a = b satisfies A)}<p>x</p>{/each}

<!-- comments: a pair holding one at the value's end is kept -->
{#each (a /* c1 */ = b)}<p>x</p>{/each}

{#each (a = /* c2 */ b)}<p>x</p>{/each}

{#each (a = b /* c3 */)}<p>x</p>{/each}

{#each (a = b || c /* c4 */)}<p>x</p>{/each}

{#each (a = b /* c8 */), i}<p>{i}</p>{/each}

{#each (a = b = c /* c9 */)}<p>x</p>{/each}

{#each (a = () => {} /* c10 */)}<p>x</p>{/each}

{#each (a = b = c /* c11 */)}<p>x</p>{/each}

{#each (a = b = c = d /* c12 */)}<p>x</p>{/each}

{#each (a = () => xs as A /* c13 */)}<p>x</p>{/each}

{#each (a = b)} // c5
	<p>x</p>
{/each}

{#each (a = (b, c))} // c14
	<p>x</p>
{/each}

{#each (a =  // c6
b)}
	<p>x</p>
{/each}

{#each // c7
(a = b)}
	<p>x</p>
{/each}

<pre>{#each (x = y)}x{/each}</pre>

<!-- a frozen head keeps the author's text, with no pair around it -->
{#each // prettier-ignore
(x  =  y)}
	<p>x</p>
{/each}

<!-- with an `as` binding, the assignment keeps its pair -->
{#each (x = y) as z}<p>{z}</p>{/each}
