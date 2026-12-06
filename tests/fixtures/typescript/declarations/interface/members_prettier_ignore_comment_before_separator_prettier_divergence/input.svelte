<script lang="ts">
	// the interface and class twins of a frozen member whose separator sits below a line comment,
	// and a class property whose terminator follows a block comment
	interface I {
		// prettier-ignore
		a:  1 // c
		;
		// prettier-ignore
		m(  ): void // c
		;
		b: 1;
	}
	class K {
		// prettier-ignore
		a  = 1 // c
		;
		// prettier-ignore
		c  = 1 /* c */;
		b = 1;
	}
</script>
