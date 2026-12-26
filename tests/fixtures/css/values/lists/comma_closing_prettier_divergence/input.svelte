<style>
	div {
		/* a comma closing the value list is authored content, so it is kept */
		transition: a,;
		/* the same, in a list that breaks one element per line */
		transition:
			a 1s ease,
			b 2s ease,;
		/* a function's argument list takes the same rule */
		background: linear-gradient(red, blue,);
		/* and so does a nameless parenthesized group, which is one */
		border-image: (red, blue,);
		/* a custom property substitutes its tokens verbatim */
		--x: a,;
		/* behind an element of several words as well */
		--w: a 1s, b 2s,;
		/* and the rule reaches a function nested in one */
		--y: rgb(1, 2, 3,);
		/* a comment in the list puts it on the source-text path, which spells the comma back too */
		--z: a /* c */, b,;
		/* a url's string argument */
		background: url('a.png',);
		background: url('a.png', 'b',);
	}
</style>
