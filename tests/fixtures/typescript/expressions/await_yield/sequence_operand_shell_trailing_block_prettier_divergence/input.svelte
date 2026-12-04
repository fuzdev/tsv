<script lang="ts">
	// A block comment ending a redundant pair around the last operand of a sequence `await` or
	// `yield` takes trails the sequence's own pair, inside the operand's.
	async () => {
		await ((a, b) /* c1 */);

		x = await ((a, b) /* c2 */);

		f(await ((a, b) /* c3 */));

		(await ((a, b) /* c4 */)).c;
	};

	function* fn() {
		yield ((a, b) /* c5 */);

		yield* ((a, b) /* c6 */);

		x = yield ((a, b) /* c7 */);

		f(yield ((a, b) /* c8 */));
	}

	// Under another operator, at a longer chain's head, and nested.
	async () => {
		!(await ((a, b) /* c9 */));

		(await ((a, b) /* c10 */))();

		await (a, await ((c, d) /* c11 */));

		await (
			(a, b) /* c12
			 */
		);
	};

	function* g() {
		(yield ((a, b) /* c13 */)) as T;

		yield yield ((a, b) /* c14 */);
	}

	// Only a sequence: an operand with a pair of its own, or a body's, keeps the comment in it.
	async () => {
		await (a ? b : c /* c15 */);

		await (a = b /* c16 */);

		await (() => (b /* c17 */));

		!(await (a /* c18 */));
	};

	// An operand a directive freezes prints its own pair.
	async () => {
		await
			// prettier-ignore
			(a,  (b /* c19 */));
	};
</script>
