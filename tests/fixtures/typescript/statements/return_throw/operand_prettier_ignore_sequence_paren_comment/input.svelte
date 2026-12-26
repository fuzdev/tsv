<script lang="ts">
	// a directive ahead of a sequence freezes it whole, the comment in its first operand's
	// parens with it
	function fn1() {
		throw (
			// prettier-ignore
			(
				// comment1
				aaa  ||  bbb), ccc
		);
	}

	function fn2() {
		return (
			// prettier-ignore
			(
				/* comment2 */
				aaa  ||  bbb), ccc
		);
	}

	function* fn3() {
		yield (
			// prettier-ignore
			(
				// comment3
				aaa  ||  bbb), ccc
		);
	}
</script>
