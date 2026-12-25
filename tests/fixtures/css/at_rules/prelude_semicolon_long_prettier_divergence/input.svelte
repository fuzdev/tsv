<style>
	/* `@custom-media`: 100 chars with the `;` - stays inline */
	@custom-media --a screen and (min-width: 768px) and (max-width: 1024px) and (aaaaaaaaaaaaaaaa: b);
	/* 101 chars - wraps after the `and` */
	@custom-media --a screen and (min-width: 768px) and (max-width: 1024px) and
		(aaaaaaaaaaaaaaaaa: b);

	/* `@media` with no block: 100 chars stays inline */
	@media screen and (min-width: 768px) and (max-width: 1024px) and (aaaaaaaaaaaaaaaaaaaaaaaaaaa: b);
	/* 101 chars - wraps */
	@media screen and (min-width: 768px) and (max-width: 1024px) and
		(aaaaaaaaaaaaaaaaaaaaaaaaaaaa: b);

	/* `@supports` with no block: 100 chars stays inline */
	@supports (display: grid) and (transform: rotate(45deg)) and (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: b);
	/* 101 chars - wraps */
	@supports (display: grid) and (transform: rotate(45deg)) and
		(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: b);
</style>
