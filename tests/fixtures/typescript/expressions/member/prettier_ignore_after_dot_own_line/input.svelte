<script lang="ts">
	// A block directive glued ahead of a lookup shares the lookup's line, so it freezes nothing.
	// Written on a line of its own behind the link's dot, it leads the link, as any block does.

	// a computed lookup
	a()
		/* prettier-ignore */ ?.[b]();
	const c = a()
		/* prettier-ignore */ ?.[b]();
	d(
		a.b
			/* prettier-ignore */ ?.[c]()
	);

	// the other spelling
	const e = a()
		/* format-ignore */ ?.[b]();

	// a dot lookup
	a()
		/* prettier-ignore */ .b();
	const f = a.b
		/* prettier-ignore */ ?.c();

	// a comment beside it, on either side
	const g = a()
		/* c */ /* prettier-ignore */ ?.[b]();
	const h = a()
		/* prettier-ignore */ /* c */ ?.[b]();
	const i = a()
		/* prettier-ignore */ // c
		?.[b]();
	const j = a()
		/* c */ // prettier-ignore
		?.[b]();
	const k = a()
		/* prettier-ignore */ // c
		.b();

	// a comment on the line above it
	const l = a()
		/* c */
		/* prettier-ignore */ ?.[b]();
	const m = a() // c
		/* prettier-ignore */ ?.[b]();
	const n = a() // c
		/* prettier-ignore */ .b();

	// a plain block takes the same place
	const o = a()
		/* c */ ?.[b]();
</script>
