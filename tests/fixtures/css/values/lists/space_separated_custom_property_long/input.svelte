<style>
	div {
		/* 100 chars - stays inline */
		--ssssss: var(--a) color-mix(in hsl, var(--b) var(--c, var(--d00000000000000000)), transparent);

		/* 102 chars - wrap between values, keep color-mix inline */
		--ssssss: var(--a)
			color-mix(in hsl, var(--b) var(--c, var(--d0000000000000000000)), transparent);

		/* Long property name with nested vars, wrapped line 100 chars - color-mix stays inline */
		--tab_hover_ssssss: var(--ssssss_inset_bottom_xs)
			color-mix(in hsl, var(--ssssss_sssss) var(--ssssss_sssss, var(--ssssss_sssss1)), transparent);
	}
</style>
