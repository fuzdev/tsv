<style>
	div {
		/* a space-separated value, its function alone on a line of 100 chars - stays flat */
		box-shadow: var(--a)
			color-mix(in hsl, var(--b) var(--c, var(--d0000000000000000000000000000000000)), transparent);
		/* 101 chars - the function breaks */
		box-shadow: var(--a)
			color-mix(
				in hsl,
				var(--b) var(--c, var(--d00000000000000000000000000000000000)),
				transparent
			);
		/* a custom property: 100 chars stays flat */
		--aaa: var(--a)
			color-mix(in hsl, var(--b) var(--c, var(--d0000000000000000000000000000000000)), transparent);
		/* 101 chars - the function breaks */
		--aaa: var(--a)
			color-mix(
				in hsl,
				var(--b) var(--c, var(--d00000000000000000000000000000000000)),
				transparent
			);
		/* `!important` counts too: 100 chars stays flat */
		margin: var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
			color-mix(in oklab, var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb), #0000 20%) !important;
		/* 101 chars - the function breaks */
		margin: var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
			color-mix(
				in oklab,
				var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb),
				#0000 20%
			) !important;
		/* a comma list, its last function alone on a line of 100 chars - stays flat */
		transition:
			opacity(red, blue),
			linear-gradient(to right, aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px, blue 20px 30%);
		/* 101 chars - the function breaks */
		transition:
			opacity(red, blue),
			linear-gradient(
				to right,
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px,
				blue 20px 30%
			);
		/* the same with `!important`: 100 chars stays flat */
		transition:
			opacity(red, blue),
			linear-gradient(to right, aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px, blue 20px 30%) !important;
		/* 101 chars - the function breaks */
		transition:
			opacity(red, blue),
			linear-gradient(
				to right,
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px,
				blue 20px 30%
			) !important;
		/* the last function of a list's last item, 100 chars - stays flat */
		transition:
			a 1s,
			var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
				linear-gradient(to right, aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px, blue 20px 30%);
		/* 101 chars - the function breaks */
		transition:
			a 1s,
			var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
				linear-gradient(
					to right,
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px,
					blue 20px 30%
				);
		/* the last function of an item the list goes on after, measured with its comma: 100 chars - stays flat */
		transition:
			var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
				linear-gradient(to right, aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px, blue 20px 30%),
			b 1s;
		/* 101 chars - the function breaks */
		transition:
			var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
				linear-gradient(
					to right,
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px,
					blue 20px 30%
				),
			b 1s;
		/* the same in a custom property's list: 100 chars stays flat */
		--aaa:
			var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
				linear-gradient(to right, aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px, blue 20px 30%),
			b, c;
		/* 101 chars - the function breaks */
		--aaa:
			var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
				linear-gradient(
					to right,
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px,
					blue 20px 30%
				),
			b, c;
		/* the last function of a custom property's last item, 100 chars - stays flat */
		--aaa:
			a 1s,
			var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
				linear-gradient(to right, aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px, blue 20px 30%);
		/* 101 chars - the function breaks */
		--aaa:
			a 1s,
			var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
				linear-gradient(
					to right,
					aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10px,
					blue 20px 30%
				);
		/* a `url()` has no break point: it overruns */
		background: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			url(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa);
	}
</style>
