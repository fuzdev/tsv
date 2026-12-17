<script lang="ts">
	async function fn1() {
		// an own-line directive at the head of an `await` or `new` operand's left spine hangs
		// the operand below the keyword, the directive leading it on a line of its own
		await (
			// prettier-ignore
			cond  ?  a : b
		).c();

		const c = await (
			/* prettier-ignore */
			d  ||  e
		).f;

		const g = new (
			// prettier-ignore
			h  ??  i
		).j();

		// an ordinary comment there takes the same line
		await (
			// c
			cond ? a : b
		).c();

		// under a unary operator the comment-holder parens give it that line
		const k = !(
			// prettier-ignore
			cond  ?  a : b
		).c();

		const l = typeof (
			// prettier-ignore
			m  +  n
		).o;

		const p = -(
			/* prettier-ignore */
			q  +  r
		)`s`;

		delete (
			// prettier-ignore
			t  ||  u
		)[v];

		// under an angle-bracket type assertion the operand drops to a continuation line
		const w = <T>(
			// prettier-ignore
			x  ??  y
		).z();

		const z = <T>(
			/* prettier-ignore */
			x  ??  y
		)[z];
	}
</script>

<p>{void (
	// prettier-ignore
	cond  ?  a : b
).c()}</p>
