<style>
	a {
		/* a property name is case-insensitive, so its value's layout is too */
		GRID-TEMPLATE-AREAS:
			'a b'
			'c d';
		GRID-TEMPLATE-ROWS:
			[a] 1fr
			[b] 2fr;
		GRID-TEMPLATE:
			'a b'
			'c d';
		GRID:
			'a b'
			'c d';
		FONT: 12px/1.5 a;
		FONT: calc(1px)/2 a;
		FONT: var(--a)/1 b;
		GRID-AREA: a / b;
		/* a custom property's name is case-sensitive and names no shorthand */
		--GRID: 'a b'
			'c d';
		--FONT: calc(1px) / 2 a;
		--Font: calc(1px)/2 a;
	}
</style>
