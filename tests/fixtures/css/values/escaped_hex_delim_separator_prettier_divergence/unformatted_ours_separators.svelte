<style>
	a {
		/* the whitespace behind a hex escape's terminator separates a word that opens with a
		delimiter, so in a list item, which that separator lays out, both spaces stay */
		b:
			d,
			b\31 
			=c;
		c:
			d,
			b\31 
			<c;
		c:
			d,
			b\31 
			>c;
		d:
			d,
			b\31 
			|c;
		e:
			d,
			b\31 
			~c;
		f:
			d,
			b\31 
			%c;
		/* where it decides no layout, the one space is the terminator */
		g: b\31  =c;
		g: f(d, b\31  =c);
		g:
			d,
			(b\31  =c) e;
		g:
			d,
			f(x b\31  =c) e;
		/* beside another word, `!important` or a comment */
		i:
			d,
			e b\31 
			=c;
		i:
			d,
			b\31 
			=c !important;
		i: /* c */
			d,
			b\31 
			=c;
		/* one space is the terminator, and the pair is one word */
		h: d, b\31 =c;
		/* an operator is a member of its own, which needs no space ahead */
		i:
			d,
			b\31  / c;
		j:
			d,
			b\31		* c;
		k:
			d,
			b\31  /* c */ e;
	}
</style>
