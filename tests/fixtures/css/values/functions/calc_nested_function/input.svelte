<div></div>

<style>
	/* calc() prints a + / - gap as authored */
	div {
		width: calc(a+b);
		/* only the nearest function counts: a function nested in calc() takes the ordinary rule */
		height: calc(foo(a + b));
		margin: calc(foo(bar(a + b, c/d)));
		padding: calc(foo(1px/2));
		/* `/` takes calc()'s rule from the nearest function alone, math or not */
		inset: min(1px/2);
		top: calc(var(--x, 1px/2));
		/* a nameless group is no function of its own, so calc() still holds */
		gap: calc((a+b));
	}
</style>
