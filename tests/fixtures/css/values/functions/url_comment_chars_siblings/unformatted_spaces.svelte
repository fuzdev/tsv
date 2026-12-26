<style>
	a {
		/* a comment opens nowhere in an unquoted url, so what follows one is read as written */
		background :  url(foo/*bar) no-repeat (1px) c (2px);
		background :  red, fn(url(foo/*bar) url(b));
		background :  url(foo/*bar), url(b);
		/* beside a comment */
		background :  url(foo/*bar) /* c */ red;
		/* an argument list */
		background :  image-set(url(foo/*bar) 1x, url(b) 2x);
		background :  fn(url(foo/*bar), url(b*/ar), url(c)) 2px;
	}
</style>
