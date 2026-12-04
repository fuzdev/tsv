<script lang="ts">
	// An indentable block comment leading a nested conditional in the alternate
	type A<T> = T extends string
		? B
		: (/* y
			 */ Aaa extends Bbb
			? C
			: D);

	// JSDoc-style star lines
	type B<T> = T extends string
		? B
		: (/** y
			 * z
			 */ Aaa extends Bbb
			? C
			: D);

	// The same block leading a nested conditional in the consequent
	type C<T> = T extends string
		? (/* y
			 */ Aaa extends Bbb
			? C
			: D)
		: B;

	// The block before a check type that breaks
	type D<T> = T extends string
		? B
		: /* y
			 */ Fn<
					Gen<Aaaaaaaaaaaaaaaaaaaaaa, (a: Bbbbbbbbbbbbbbbbbbbbbbb, b: Ccccccccccc) => D>
			  >[1] extends (e: infer E) => any
			? E
			: never;

	// A line comment inside the broken check type
	type E<T> = T extends string
		? B
		: Fn<
					// c
					Gen<Aaaaaaaaaaaaaaaaaaaaaa, (a: Bbbbbbbbbbbbbbbbbbbbbbb, b: Ccccccccccc) => D>
			  >[1] extends (e: infer E) => any
			? E
			: never;

	// A line comment trailing the nested test
	type F<T> = T extends string
		? B
		: Fn<
					Gen<Aaaaaaaaaaaaaaaaaaaaaa, (a: Bbbbbbbbbbbbbbbbbbbbbbb, b: Ccccccccccc) => D>
			  >[1] extends (e: infer E) => any // t
			? E
			: never;

	// A line comment in the `:` gap before a nested test that breaks
	type G<T> = T extends string
		? B
		: // note
			Fn<
					Gen<Aaaaaaaaaaaaaaaaaaaaaa, (a: Bbbbbbbbbbbbbbbbbbbbbbb, b: Ccccccccccc) => D>
			  >[1] extends (e: infer E) => any
			? E
			: never;
</script>
