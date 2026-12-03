<style>
	div {
		/* an unbreakable operand and its operator at 100 chars - both stay on the line */
		border-radius: wordaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa /
			var(--cccccccccccccccccccc) var(--dddddddddddddddddddddddddddd);
		/* 101 chars - the operator wraps with the operand after it */
		border-radius: wordaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
			/ var(--cccccccccccccccccccc) var(--dddddddddddddddddddddddddddd);
		/* 102 chars */
		border-radius: wordaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
			/ var(--cccccccccccccccccccc) var(--dddddddddddddddddddddddddddd);
		/* inside calc(), a dimension operand: 100 chars */
		width: calc(
			111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111px *
				var(--bbbbbbbbbbbbbbbb)
		);
		/* 101 chars */
		width: calc(
			1111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111px
				* var(--bbbbbbbbbbbbbbbb)
		);
		/* 102 chars */
		width: calc(
			11111111111111111111111111111111111111111111111111111111111111111111111111111111111111111111px
				* var(--bbbbbbbbbbbbbbbb)
		);
	}
</style>
