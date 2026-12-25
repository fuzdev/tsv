<style>
	div {
		/* 101 chars - we break to stay within 100, Prettier tolerates the overage */
		box-shadow:
			var(--a)
				color-mix(in hsl, var(--b) var(--c, var(--d00000000000000000000000000)), transparent),
			var(--e)
				color-mix(in hsl, var(--f) var(--g, var(--h00000000000000000000000000)), transparent);
		/* a custom property's comma list takes the same boundary: 100 chars stays inline */
		--list:
			url(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa) top,
			b, c;
		/* 101 chars - the item's last member wraps */
		--list:
			url(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
				top,
			b, c;
		/* the list's last item, measured with its `;`: 100 chars stays inline */
		--list:
			a 1s,
			bbbbbbbbbbbbbbbb bbbbbbbbbbbbbbbbbbbbbbbbbb ccccccccccccccccccccccccccccccccccccccccccccccccc;
		/* 101 chars - its last word wraps */
		--list:
			a 1s,
			bbbbbbbbbbbbbbbb bbbbbbbbbbbbbbbbbbbbbbbbbb
				cccccccccccccccccccccccccccccccccccccccccccccccccc;
		/* so is a list that holds a comment: 100 chars stays inline */
		--list:
			a 1s,
			bbbbbbbbbbbbbbbb /* c */ bbbbbbbbbbbbbbbbbbbbbbbbbb ccccccccccccccccccccccccccccccccccccccccc;
		/* 101 chars - its last word wraps */
		--list:
			a 1s,
			bbbbbbbbbbbbbbbb /* c */ bbbbbbbbbbbbbbbbbbbbbbbbbb
				cccccccccccccccccccccccccccccccccccccccccc;
	}
</style>
