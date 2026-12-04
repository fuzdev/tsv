<style>
	a {
		/* a property name is case-insensitive, so its value's layout is too */
		grid-template-areas:
			'a b'
			'c d';
		grid-template-rows:
			[a] 1fr
			[b] 2fr;
		grid-template:
			'a b'
			'c d';
		grid:
			'a b'
			'c d';
		font: 12px/1.5 a;
		font: calc(1px)/2 a;
		font: var(--a)/1 b;
		grid-area: a / b;
		/* a custom property's name is case-sensitive and names no shorthand */
		--GRID: 'a b' 'c d';
		--FONT: calc(1px) / 2 a;
		--Font: calc(1px)/2 a;
	}
</style>
