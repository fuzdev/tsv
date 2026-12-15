<script lang="ts">
	// Once the parameter list breaks, a decorator and its rest parameter are one group
	// joined by a `line`: the decorator keeps the `...`'s line while the pair fits,
	// and drops to its own line when it does not.

	class Boundary {
		// The pair is exactly 100 wide, so the decorator stays on the rest's line
		fits100(
			b: Bb,
			@dec ...aaa: SomeLongTypeName<Aaaaaaaaaaaa, Bbbbbbbbbbbb, Cccccccccccc, Ddddddddddddddddddd>[]
		) {}
		// One char more and the pair breaks — the decorator takes its own line
		breaks101(
			b: Bb,
			@dec
			...aaa: SomeLongTypeName<Aaaaaaaaaaaa, Bbbbbbbbbbbb, Cccccccccccc, Dddddddddddddddddddd>[]
		) {}

		// A sole rest parameter never hugs: the list breaks, then the object type expands
		sole(
			@dec
			...a: {
				aaa: Aaaa;
				bbb: Bbbb;
				ccc: Cccc;
				ddd: Dddd;
				eee: Eeee;
				fff: Ffff;
				ggg: Gggg;
				hhh: Hhhh;
				iii: Iiii;
			}[]
		) {}

		// Beside a parameter property
		constructor(
			@Inject(TOKEN) private readonly aaaaaa: Aaaaaa,
			@Inject(TOKEN) ...bbbbbb: SomeLongTypeName<Aaaaaaa, Bbbbbbbbbbbbbbbbbbbbbbb>[]
		) {}
	}
</script>
