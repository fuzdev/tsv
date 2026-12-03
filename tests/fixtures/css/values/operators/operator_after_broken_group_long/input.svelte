<style>
	div {
		/* a broken group keeps the operator after it on its closing line */
		width: calc(
			(
					var(--aaaaaaaaaaaaaaaaaaaa, 0) + var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, 0) +
						var(--cccccccccccccccccccccccc, 0)
				) *
				1ms
		);
		width: calc(
			(
					var(--aaaaaaaaaaaaaaaaaaaa, 0) + var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, 0) +
						var(--cccccccccccccccccccccccc, 0)
				) /
				2
		);
		width: calc(
			(
					var(--aaaaaaaaaaaaaaaaaaaa, 0) + var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, 0) +
						var(--cccccccccccccccccccccccc, 0)
				) +
				2px
		);
		width: calc(
			(
					var(--aaaaaaaaaaaaaaaaaaaa, 0) + var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, 0) +
						var(--cccccccccccccccccccccccc, 0)
				) -
				2px
		);
		/* a broken function keeps the operator after it on its closing line */
		width: calc(
			max(
					var(--aaaaaaaaaaaaaaaaaaaa, 0),
					var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, 0),
					var(--cccccccccccccccc)
				) *
				2
		);
		/* outside calc() */
		width: max(
			(
					var(--aaaaaaaaaaaaaaaaaaaa, 0) + var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, 0) +
						var(--cccccccccccccccccccccccc, 0)
				) *
				2,
			1px
		);
		/* each level of nested groups */
		width: calc(
			(
					(
							var(--aaaaaaaaaaaaaaaaaaaa, 0) + var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, 0) +
								var(--cccccccccccccccccccccccc, 0)
						) *
						2
				) *
				3
		);
		/* a custom property's value, past the `font` / custom-property slash rule */
		--x: calc(
			(
					var(--aaaaaaaaaaaaaaaaaaaa, 0) + var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, 0) +
						var(--cccccccccccccccccccccccc, 0)
				) /
				2
		);
		/* the `font` shorthand, a function before a spaced top-level slash */
		font: italic bold
			calc(
				(
						var(--aaaaaaaaaaaaaaaaaaaa, 0) + var(--bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, 0) +
							var(--ccccccccccc, 0)
					) /
					2
			) /
			1.5 sans-serif;
		/* a colour function keeps the operator after it on its line */
		border-image: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
			hsl(120deg 20% 30%) / 2 var(--b) var(--c);
		/* an operand and its operator at 100 chars - the operand stays inline */
		width: calc(
			var(--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa) *
				var(--bbbbbbbbbbbbbbbbbbbbb) * var(--ccccccccccccccccccc)
		);
		/* at 101 chars - the operand breaks rather than parting from its operator */
		width: calc(
			var(
					--aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
				) *
				var(--bbbbbbbbbbbbbbbbbbbbb) * var(--ccccccccccccccccccc)
		);
	}
</style>
