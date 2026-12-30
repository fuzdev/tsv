<script lang="ts">
	// a doubled pair down the edge of an operator keeps one pair, around the comment
	x = (
		a
	): keyof (
		C /* x1
		 */
	) => 1;

	x = (
		a
	): keyof (
		C // x2
	) => 1;

	x = (
		a
	): unique (
		symbol /* x3
		 */
	) => 1;

	// a function type opens on a `(` of its own, so one pair around it holds the comment
	x = (
		a
	): (
		() => D /* x4
		 */
	) => 1;

	// a name down the edge of a constructor type or a conditional takes a second, tight pair:
	// one pair ahead of the `=>` reads as a parameter list
	x = (
		a
	): new () => (
		(C) /* x5
		 */
	) => 1;

	x = (
		a
	): new () => (
		(C) // x6
	) => 1;

	// a type a `(` cannot misread keeps the outer pair alone
	x = (
		a
	): new () => (
		C[] /* x7
		 */
	) => 1;

	// a last member and a conditional's false branch keep the pair the same way
	x = (
		a
	):
		| A
		| (
				(B) // x9
		  ) => 1;

	x = (
		a
	):
		| A
		| (
				B[] /* x10
				 */
		  ) => 1;

	x = (
		a
	): A &
		(
			(B) /* x11
			 */
		) => 1;

	x = (
		a
	): A extends B
		? C
		: (
				(D) // x12
			) => 1;

	// so does a false branch that is a conditional itself
	x = (
		a
	): A extends B
		? C
		: (
			D extends E ? F : G /* x13
			 */
		) => 1;

	// a pair the last member needs is the one kept, inside an outer pair that strips
	x = (
		a
	):
		| A
		| (
				() => D /* x14
				 */
		  ) => 1;

	// an `infer`'s constraint keeps the pair, a conditional one the pair it needs anyway
	x = (
		a
	): infer U extends (
		C | D /* x15
		 */
	) => 1;

	x = (
		a
	): (
		infer U extends C[] /* x16
		 */
	) => 1;

	x = (
		a
	): infer U extends (
		A extends B ? C : D /* x17
		 */
	) => 1;

	// a union of one member is that member, so its name takes the tight pair
	x = (
		a
	): (
		(C) /* x18
		 */
	) => 1;

	x = (
		a
	): a is (
		(C) // x19
	) => 1;

	// inside a pair its parent needs, the comment stays in the pair that holds it
	x = (
		a
	): A &
		(
			| B
			| (() => D /* x20
			   */)
		) => 1;

	x = (
		a
	): A &
		(
			| B
			| (
					C[] // x21
			  )
		) => 1;

	// with no line break ahead of the `=>` to hold, both pairs strip
	x = (a): keyof C /* x8 */ => 1;
</script>
