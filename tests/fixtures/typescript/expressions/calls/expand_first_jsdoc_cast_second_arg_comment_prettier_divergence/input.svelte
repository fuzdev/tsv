<script>
	// a plain block comment ahead of a JSDoc cast second argument is the first argument's
	// comment to prettier, which declines the expand-first hug for it; tsv breaks the
	// arguments out too and keeps the comment ahead of the cast, where it was written
	foo(
		() => {
			doThing();
		},
		/* c */ /** @type {T} */ ({})
	);

	// the same with a non-empty object and an identifier inside the cast
	foo(
		() => {
			doThing();
		},
		/* c */ /** @type {T} */ ({ a: 1 })
	);
	foo(
		() => {
			doThing();
		},
		/* c */ /** @type {T} */ (x)
	);

	// control: a comment ahead of a bare second argument leads it, and the hug stays
	foo(() => {
		doThing();
	}, /* c */ x);
</script>
