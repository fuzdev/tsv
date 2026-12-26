<style>
	a {
		/* an operator glued to a string ends it, and is still glued before a number or a string */
		grid-template: "head head" "nav main"/ 1fr 1fr;
		grid-template: "head head"/1fr 1fr;
		grid-template: "a a" 100px "b b" / auto 1fr;
		content: url(a.png) / "b";
		content: "a"/"b";
		content: "a"-"b";
		content: "a"-b;
		/* a slash is spaced before a word or a function */
		grid-template: "a a" / auto;
		content: "a" / attr(alt);
		/* in a function's arguments */
		content: fn("a"/1, "b"/"c");
		/* a quote inside the string */
		content: "it's"/ 1;
		/* in a custom property */
		--b: "a"/1;
	}
</style>
