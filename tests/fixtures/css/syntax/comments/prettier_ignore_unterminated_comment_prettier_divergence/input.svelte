<style>
	/* the last declaration has no semicolon: the gap ahead of its comment is frozen as written */
	a {
		/* prettier-ignore */
		b:   c   /* d */
	}
	a {
		/* prettier-ignore */
		b:   c/* d */
	}
	a {
		/* prettier-ignore */
		b:   c
			/* d */
	}
	a {
		/* prettier-ignore */
		b:   c  !important   /* d */
	}
	/* a custom property, where both formatters keep the gap */
	a {
		/* prettier-ignore */
		--b:   c
			/* d */
	}
	/* a semicolon behind the comment, where both keep it too */
	a {
		/* prettier-ignore */
		b:   c   /* d */  ;
	}
</style>
