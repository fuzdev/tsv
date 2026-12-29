<script>
	// While - a block glued to the body below the `)` keeps the break
	while (a)
		/* c */ fn();

	// While - JSDoc cast
	while (a)
		/** @type {T} */ (b).c();

	// Do
	do
		/* c */ fn();
	while (a);

	// Do - JSDoc cast
	do
		/** @type {T} */ (b).c();
	while (a);

	// Control - on the head's line the block stays there
	while (a) /* c */ fn();
	do /* c */ fn();
	while (a);
</script>
