<!-- a block ending the comma's line in a sequence a line comment breaks, inside a block head in a
whitespace-sensitive element: the next operand goes below it -->
<pre>{#if (a, /* c1 */
	// c2
	b) * c}x{/if}</pre>

<pre>{#each (a, /* c1 */
	// c2
	b) as item}{item}{/each}</pre>

<pre>{#key (a, /* c1 */
	// c2
	b) * c}x{/key}</pre>

<!-- another block on a line of its own between the two -->
<pre>{#if (a, /* c1 */
	/* c2 */
	// c3
	b) * c}x{/if}</pre>

<!-- the line comment in a later gap -->
<pre>{#if (a, /* c1 */
	b, // c2
	c) * d}x{/if}</pre>
