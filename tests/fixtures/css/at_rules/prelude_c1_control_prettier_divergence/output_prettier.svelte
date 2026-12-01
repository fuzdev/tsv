<style>
	/* a C1 control (U+0085) glued to a `)` or a string is glued text, and stays where it stands */
	@import  'a';
	@namespace a  'b';
	@namespace a 'b' ;
	@custom-media --a (b) ;
	@media (a)  {
		b {
			color: red;
		}
	}
	@media (a) and (b) {
		b {
			color: red;
		}
	}
	@supports (a: b)  {
		b {
			color: red;
		}
	}
	@supports (a: b) and (c: d) {
		b {
			color: red;
		}
	}
</style>
