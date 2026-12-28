<style>
	a {
		/* spaces ahead of the semicolon */
		/* format-ignore */
		b:   c   ;
		/* on a line of its own */
		/* format-ignore */
		b:   c
		;
		/* behind `!important` */
		/* format-ignore */
		b:   c  !important  ;
		/* the prettier-ignore control */
		/* prettier-ignore */
		b:   c   ;
		b: c;
	}

	/* the last declaration, with no semicolon */
	a {
		/* format-ignore */
		b:   c
	}
	a {
		/* prettier-ignore */
		b:   c
	}
	@font-face {
		/* format-ignore */
		b:   c   ;
		/* format-ignore */
		b:   c
	}
</style>
