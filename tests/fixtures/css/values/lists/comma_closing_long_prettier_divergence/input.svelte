<style>
	div {
		/* a comment routes the value to the source-extracting path; at 100 columns it stays inline */
		background: linear-gradient(/* k */ #000 0%, #111 2%, #222 30%, #333 50%, #444 90%, #555 100%,);
		/* one column more (101) breaks those arguments one per line, closing comma on the last */
		background: linear-gradient(
			/* k */ #000 0%,
			#111 2%,
			#222 30%,
			#333 50%,
			#444 90%,
			#5555 100%,
		);
		/* a broken list reserves the `,;` its last element takes, so at 100 the element stays flat */
		transition:
			a 1s,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb 1s ccccccccccccccccccccccccccccccccccccccccccccc,;
		/* one column more (101) and that element wraps at its space rather than overrunning */
		transition:
			a 1s,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb 1s
				cccccccccccccccccccccccccccccccccccccccccccccc,;
		/* ` !important` is reserved behind the closing comma: at 100 the element stays flat */
		transition:
			a 1s,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb 1s ccccccccccccccccccccccccccccccccccccccccccccccc, !important;
		/* one column more (101) and the element wraps */
		transition:
			a 1s,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb 1s
				cccccccccccccccccccccccccccccccccccccccccccccccc, !important;
		/* a list on the colon's line counts both too: at 100 it stays there */
		will-change: aaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccc, !important;
		/* one column more (101) breaks after the colon */
		will-change:
			aaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, ccccccccccccccccccccccccccc, !important;
		/* a last function alone on its line counts the `,;`: at 100 it stays flat */
		transition:
			opacity(red, blue),
			linear-gradient(to right, ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc),;
		/* one column more (101) and it breaks inside its parens */
		transition:
			opacity(red, blue),
			linear-gradient(
				to right,
				cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
			),;
	}
</style>
