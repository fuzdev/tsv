<script lang="ts">
	// A block comment ending the comma's line stays there when the list breaks on width, and
	// the next item goes below - a tuple, type arguments and type parameters alike
	type A = [
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc
	];
	type B = Foo<
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc
	>;
	type C<
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc
	> = 1;

	// A tuple keeps the author's blank line below the comment
	type D = [
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		, /* c */

		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc
	];

	// Contrast - a list that fits prints on one line
	type E = [A, /* c */ B];
	type F = Foo<A, /* c */ B>;
</script>
