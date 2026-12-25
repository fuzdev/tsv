<style>
	div {
		/* 100 chars: the value fits the colon's line and stays inline */
		GRID-TEMPLATE-COLUMNS: [a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1fr [b] 2fr;
		/* 101 chars: the value drops beneath the colon as a row */
		GRID-TEMPLATE-COLUMNS:
			[a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1fr [b] 2fr;
		/* a long track list packs greedily into rows beneath the colon, each row at most 100 chars */
		GRID-TEMPLATE-COLUMNS:
			[abcd] 1fr [b] 2fr [c] 3fr [d] 4fr [e] 5fr [f] 6fr [g] 7fr [h] 8fr [i] 9fr [j] 10fr [k] 11fr
			[l] 12fr [m] 13fr;
		/* the leading comment run stays on the colon's line, outside the rows */
		GRID-TEMPLATE-COLUMNS: /* c */
			[a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1fr [b] 2fr;
		/* 100 chars with a comment inside: the value stays inline */
		GRID-TEMPLATE-COLUMNS: [a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa /* c */ 1fr [b] 2fr;
		/* 101 chars: it drops beneath the colon */
		GRID-TEMPLATE-COLUMNS:
			[a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa /* c */ 1fr [b] 2fr;
		/* a comment inside the value rides the row */
		GRID-TEMPLATE-COLUMNS:
			[a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa /* c */ 1fr;
		/* area strings wrap the same way */
		GRID-TEMPLATE-AREAS:
			'aaaaaaaaaa aaaaaaaaaa aaaaaaaaaa aaaaaaaaaa aaaaaaaaaa aaaaaaaaaa aaaaaaaaaa aaaaaa' 'b';
		/* the grid shorthand with a slash */
		GRID:
			'abcdef' 1fr 'b' 2fr 'c' 3fr 'd' 4fr 'e' 5fr 'f' 6fr 'g' 7fr 'h' 8fr 'i' 9fr 'j' 10fr 'k' 11fr
			/ auto;
		/* a function before the slash keeps the grid's own gap: the slash wraps with the next row */
		GRID-TEMPLATE:
			[a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1fr minmax(100px, 1fr)
			/ auto 1fr;
		/* a last function alone on its row: 100 chars with its `;` stays flat */
		GRID-TEMPLATE-COLUMNS:
			[a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1fr
			minmax(1rem, ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc);
		/* 101 chars: the function breaks on its own row */
		GRID-TEMPLATE-COLUMNS:
			[a] aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1fr
			minmax(
				1rem,
				cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			);
	}
</style>
