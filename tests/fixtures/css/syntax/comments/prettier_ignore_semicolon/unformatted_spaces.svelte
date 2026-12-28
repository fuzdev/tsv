<style>
	a {
		/* the directive freezes the declaration's semicolon as written: spaces ahead of it */
		/* prettier-ignore */
		b:   c   ;
		/* on a line of its own, and below a blank line */
		/* prettier-ignore */
		b:   c
		;
		/* prettier-ignore */
		b:   c

		;
		/* behind a comment */
		/* prettier-ignore */
		b:   c /* d */ ;
		/* prettier-ignore */
		b:   c
			/* d */
		;
		/* behind `!important` */
		/* prettier-ignore */
		b:   c  !important  ;
		/* prettier-ignore */
		b:   c!important /* ; } */  ;
		/* a list */
		/* prettier-ignore */
		b:   c,
			d  ;
		/* a semicolon inside the value */
		/* prettier-ignore */
		content:   "a;b}"  ;
		/* prettier-ignore */
		b:   url(a;b)  ;
		/* a custom property */
		/* prettier-ignore */
		--b:   c   ;
		/* prettier-ignore */
		--b:   ;
		/* a comment or a blank line after it */
		/* prettier-ignore */
		b:   c   ;   /* d */
		/* prettier-ignore */
		b:   c
		;   /* d */
		/* prettier-ignore */
		b:   c   ;

		/* no gap, and no directive */
		/* prettier-ignore */
		b:   c;
		b:  c  ;
	}

	/* the last declaration, with its semicolon below it and a comment behind that */
	a {
		/* prettier-ignore */
		b:   c
		;   /* d */
	}

	/* the last declaration, with no semicolon: none is added */
	a {
		/* prettier-ignore */
		b:   c
	}
	a {
		/* prettier-ignore */
		b:   c  !important   
	}
	a {
		/* prettier-ignore */
		--b:   c
	}
	a {
		/* prettier-ignore */
		--b:   
	}

	/* a comment after it, on its line and on lines of its own */
	a {
		/* prettier-ignore */
		b:   c /* d */   
	}
	a {
		/* prettier-ignore */
		b:   c
		/* d */
		/* e */
	}
	a {
		/* prettier-ignore */
		b:   c  !important
		/* d */
	}
	a {
		/* prettier-ignore */
		--b:   c
		/* d */
	}

	/* a nested rule, an at-rule in a rule, a descriptor */
	a {
		b {
			/* prettier-ignore */
			c:   d   ;
			/* prettier-ignore */
			c:   d
		}
		@media (e) {
			/* prettier-ignore */
			c:   d   ;
			/* prettier-ignore */
			c:   d
		}
	}
	@font-face {
		/* prettier-ignore */
		b:   c   ;
		/* prettier-ignore */
		b:   c
	}
</style>
