<style>
	a {
		/* a hex escape owns one whitespace, its terminator; the separator is the next */
		color: \31	 b;
		border-color: a\31  b c\32  d;
		transition: \31   2s;
		grid-area: \000031

			b;
		content: \31  'b';
		background: \31  #abc;
		filter: \31  f(b);
		width: 5p\31  b;
		outline: #a\31  b;
		quotes: f\31  (b);
		grid-template-columns: [a\31  b] 1fr;
		list-style: x\41  .50;
		margin: \31  -1;
		padding: \31  0.5;
		animation: \31   !important;
		/* the paren after a separator opens a block, not the function the escape would name */
		src: \31  (b);
		/* inside a function */
		inset: f( \31 	b );
		top: f(a, \31  b);
		left: var(--a, \31  b);
		color: rgb(a\31  b c);
		right: calc(\31  + 2px);
		bottom: calc(\31  - 2px);
		/* around a comment */
		gap: /* c */ \31  b;
		row-gap: \31  b /* c */ d;
		/* a custom property */
		--a: \31  b;
		--b: \31  2s, c\32  d;
		/* grid rows */
		grid-template-areas:
			a\31  b
			c;
		/* one space is the terminator alone: one token */
		float: \31 b;
		clear: \31 -1;
		/* a seventh digit is the name's own, so the space behind it is the separator */
		zoom: a\00000031  b;
		/* a token that needs no space before it ends the escape by itself */
		order: f(\31  , b\32  );
		flex:  \31  /  2;
		flex: \31  *  2;
		/* an identity escape has no terminator */
		cursor: a\,   b;
	}
	b {
		transition: \31   2s,a\32 	b;
		mask: /* c */
			\31  b,
			c;
	}
</style>
