<script lang="ts">
	// a directive trailing the opening brace is inert — type-literal and interface
	// member lists format normally
	type L = {
		// prettier-ignore
		a:   1;
		b: 2;
	};
	interface A {
		// prettier-ignore
		a:   1;
		b: 2;
	}
	// the block spelling, on a type literal the author expanded
	type M = {
		/* prettier-ignore */
		a:   1;
		b: 2;
	};
	interface B {
		/* prettier-ignore */
		a:   1;
		b: 2;
	}
</script>
