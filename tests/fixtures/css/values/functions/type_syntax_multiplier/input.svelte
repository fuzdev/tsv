<div></div>

<style>
	/* css-values-5 forbids whitespace before a <syntax-multiplier>, so it stays glued */
	div {
		border-radius: attr(br type(<length>+));
		background: attr(bg type(<color>#));
		margin: attr(data-margin type(<percentage>+ | <number>+ | auto));
		padding: attr(data-p type(<length> | <percentage>));
		aspect-ratio: attr(data-ar type(*));
		/* only the nearest function counts: a function nested in type() takes the ordinary rule */
		width: attr(data-w type(foo(a + b)));
		height: attr(data-h type(foo(<length> +)));
		/* a nameless group is no function of its own, so type() still holds */
		inset: attr(data-i type((<length>+)));
	}
</style>
