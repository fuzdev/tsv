<style>
	a {
		/* a value comment whose body holds a closing paren, in a list that takes one item per line */
		transition:
			red 1px,
			fn(aa, /* a) */ bb);
		transition:
			red 1px,
			fn(/* ) */ aa, bb /* :) */) 2px,
			cc;
		transition:
			red 1px,
			fn(aa /* ) */, bb /* ( */);
		/* nested functions, a sign, an operator, a bare group */
		transition:
			red 1px,
			fn(gn(aa, /* ) */ bb), /* )) */ cc);
		transition:
			red 1px,
			-fn(aa, /* ) */ bb);
		transition:
			red 1px,
			aa/fn(bb, /* ) */ cc);
		transition:
			red 1px,
			max(1px, /* ) */ 2px) * 2;
		transition:
			red 1px,
			(1px /* ) */ 2px);
		/* what the comment holds beside the paren is text too */
		transition:
			red 1px,
			fn(aa, /* 'a, b) */ 0.5px);
		/* a function past the print width breaks its arguments, not the comment */
		transition:
			red 1px,
			fn(
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				/* ) */ bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
			);
	}
	b {
		/* a grid row */
		grid-template-columns:
			[a] 1fr
			minmax(1px, /* ) */ 2fr) [b]
			repeat(2, /* a) */ minmax(1px, 2fr));
		grid:
			'a b' 1fr
			/ minmax(1px, /* ) */ 2fr);
	}
	c {
		/* no comment opens in an unquoted url: the next paren closes it */
		background: fn(aa, url(foo/*bar));
		background: fn(2px, url(foo/*bar)) 3px;
		/* a name that only ends in `url` is another function, with its comments */
		transition:
			red 1px,
			\.url(/* ) */ aa);
		transition:
			red 1px,
			a\:url(/* ) */ aa);
		transition:
			red 1px,
			#url(/* ) */ aa);
		transition:
			red 1px,
			$url(/* ) */ aa);
		width: \.url(/* ) .50 */ aa, 0.5px);
	}
</style>
