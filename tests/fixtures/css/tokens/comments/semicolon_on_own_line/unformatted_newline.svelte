<style>
	a {
		b: c
		; /* d */
		b: c
		; /* d */ /* e */
		/* f */
		b: c /* d */
		; /* e */
		--b: c
		; /* d */
		b:
			c,
			d e
			; /* f */
		b: c
		;
		/* d */

		b: c
		; /* d */

		b: c
		;
	}

	@font-face {
		b: c
		; /* d */
	}

	@media (a) {
		b {
			c: d
			; /* e */
		}
	}
</style>
