<script lang="ts">
	// A line comment ending the parameter's line stays there, ahead of a block comment the
	// author wrote behind a comma on the next line
	function fn1(
		a // c1
		, /* c2 */
		b
	) {}
	const fn2 = (
		a // c1
		, /* c2 */
		b
	) => a;
	class A {
		m(
			a // c1
			, /* c2 */
			b
		) {}
	}

	// The block's own line comment stays behind it
	function fn3(
		a // c1
		, /* c2 */ // c3
		b
	) {}
</script>
