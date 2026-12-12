<style>
	/* A directive glued before a construct freezes it and moves onto a line of its own */
	/* prettier-ignore */
	a  >  b { c : d; }

	e {
		f: g;
		/* prettier-ignore */
		h:   i;
		/* prettier-ignore */
		j  >  k { l : m; }
	}

	/* prettier-ignore */
	@media   (n)   {}
</style>
