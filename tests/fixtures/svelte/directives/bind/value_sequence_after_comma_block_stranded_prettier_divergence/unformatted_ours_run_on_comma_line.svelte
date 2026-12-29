<!-- a block comment ending the comma's line stays there, and the next operand goes below -->
<input
	bind:value={
		get, /* c */
		set
	}
/>

<!-- each comment keeps the author's side of the comma -->
<input
	bind:value={
		get /* c1 */, /* c2 */
		set
	}
/>

<!-- a block behind a multi-line one stays on the comma's line with it -->
<input
	bind:value={
		get, /* c1
		 c1 */ /* c2 */
		set
	}
/>

<!-- the author's blank line below the comment is kept -->
<input
	bind:value={
		get, /* c */

		set
	}
/>

<!-- a comment in a pair the output drops waits for the line's end, so the block leads the next
operand -->
<input
	bind:value={
		() => x + (a
			/* c1 */
		), /* c2 */
		(v) => z
	}
/>

<!-- a multi-line block ahead of the comma leaves nothing held, so the block stays on the comma's
line -->
<input
	bind:value={
		() =>
			fn(x + (a // c1
			)) /* c2
		 c2 */, /* c3 */
		(v) => z
	}
/>
