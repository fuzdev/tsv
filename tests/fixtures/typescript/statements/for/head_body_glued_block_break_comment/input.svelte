<script>
	// For - a block glued to the body below the `)` keeps the break
	for (;;)
		/* c */ fn();
	for (let i = 0; i < 2; i++)
		/* c */ fn();

	// For - JSDoc cast
	for (;;)
		/** @type {T} */ (b).c();

	// For-in
	for (const k in o)
		/* c */ fn();

	// For-of
	for (const k of o)
		/* c */ fn();
	for (const k of o)
		/** @type {T} */ (b).c();

	// For-await
	async () => {
		for await (const k of o)
			/* c */ fn();
	};

	// Control - on the header's line the block stays there
	for (;;) /* c */ fn();
	for (const k in o) /* c */ fn();
	for (const k of o) /* c */ fn();
</script>
