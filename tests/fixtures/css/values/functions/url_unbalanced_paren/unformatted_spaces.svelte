<style>
	a {
		/* a paren that nothing balances is the url's text: the next close ends it */
		background :  url(a(b) red;
		background :  url(((a(b) red;
		background :  url(a(b) url(c(d)) red;
		color :  red, url(a(b), blue;
		/* a close behind it that balances the paren is the url's own */
		background :  url(a(1).png) red;
		background :  url(a(1)(2).png) red;
		background :  url(a(b)')'c) red;
		background :  image-set(url(a(1).png) 1x, url(b) 2x);
	}
</style>
