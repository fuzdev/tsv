<script lang="ts">
	// An alternate-nested conditional's check type continues one level past the `:` plus two columns
	type A<T> = T extends string
		? B
		: Fn<
					Gen<Aaaaaaaaaaaaaaaaaaaaaa, (a: Bbbbbbbbbbbbbbbbbbbbbbb, b: Ccccccccccc) => D>
			  >[1] extends (e: infer E) => any
			? E
			: never;

	// An object check type in the alternate: members two levels past the `:`, `}` at the offset
	type B<T> = T extends string
		? B
		: {
					aaaaaaaaaaaaaaaaaa: string;
					bbbbbbbbbbbbbbbbbbbbb: number;
					ccccccccccccccccc: boolean;
			  } extends T
			? C
			: D;

	// An extends type that breaks in the alternate
	type C<T> = T extends string
		? B
		: T extends {
					aaaaaaaaaaaaaaaaaa: string;
					bbbbbbbbbbbbbbbbbbbbb: number;
					ccccccccccccc: infer U;
			  }
			? U
			: D;

	// A union check type in the alternate hangs its members two levels past the `:`
	type D<T> = T extends string
		? B
		:
					| 'aaaaaaaaaaaaaaaaaaaaa'
					| 'bbbbbbbbbbbbbbbbbbbbbbbbbbb'
					| 'cccccccccccccccccccccccc'
					| 'ddddddd' extends T
			? C
			: D;

	// An intersection check type in the alternate hangs its members two levels past the `:`
	type J<T> = T extends string
		? B
		: Aaaaaaaaaaaaaaaaaaaaaaaa &
					Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb &
					Cccccccccccccccccccccccccc &
					Ddddddddddd extends T
			? C
			: D;

	// A consequent-nested conditional's check type continues one level past the `?`
	type E<T> = T extends string
		? Fn<
				Gen<Aaaaaaaaaaaaaaaaaaaaaa, (a: Bbbbbbbbbbbbbbbbbbbbbbb, b: Ccccccccccc) => D>
			>[1] extends (e: infer E) => any
			? E
			: never
		: B;

	// A consequent-nested extends type
	type F<T> = T extends string
		? T extends {
				aaaaaaaaaaaaaaaaaa: string;
				bbbbbbbbbbbbbbbbbbbbb: number;
				ccccccccccccc: infer U;
			}
			? U
			: D
		: B;

	// Each level of a chain takes the same geometry from its own `:`
	type G<T> = T extends string
		? B
		: T extends number
			? C
			: Fn<
						Gen<Aaaaaaaaaaaaaaaaaaaaaa, (a: Bbbbbbbbbbbbbbbbbbbbbbb, b: Ccccccccccc) => D>
				  >[1] extends (e: infer E) => any
				? E
				: never;

	// A parenthesized constructor check type in the consequent opens its parens at the test's level
	type K<T> = T extends string
		? (new (
				a: Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
			) => Rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr) extends Eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee
			? C
			: D
		: B;

	// A parenthesized function check type in the alternate opens its parens at the test's offset
	type L<T> = T extends string
		? B
		: ((
					a: Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
			  ) => Rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr) extends infer U extends string
			? C
			: D;

	// The same test in a parameter's annotation
	function fn<T>(
		a: T extends string
			? B
			: Fn<
						Gen<Aaaaaaaaaaaaaaaaaaaaaa, (a: Bbbbbbbbbbbbbbbbbbbbbbb, b: Ccccccccccc) => D>
				  >[1] extends (e: infer E) => any
				? E
				: never
	) {}

	// 100 chars - the alternate's broken check type keeps its argument line inline
	type H<T> = T extends string
		? B
		: Fn<
					Gen<Aaaaaaaaaaaaaaaaaaaaaaaaaaaa, (a: Bbbbbbbbbbbbbbbbbbbbbbbbb, b: Ccccccccccccccc) => D>
			  >[1] extends (e: infer E) => any
			? E
			: never;

	// 101 chars - the argument line breaks too
	type I<T> = T extends string
		? B
		: Fn<
					Gen<
						Aaaaaaaaaaaaaaaaaaaaaaaaaaaa,
						(a: Bbbbbbbbbbbbbbbbbbbbbbbbb, b: Cccccccccccccccc) => D
					>
			  >[1] extends (e: infer E) => any
			? E
			: never;
</script>
