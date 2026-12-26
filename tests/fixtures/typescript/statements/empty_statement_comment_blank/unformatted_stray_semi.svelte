<script lang="ts">
	// A comment ahead of a dropped `;`, with a blank on each side of the `;`: the two gaps
	// are one gap in the output, so one blank line stands there.
	fn1();
	// c1

	;

	fn2();

	// a block comment, and a run of two
	fn3();
	/* c2 */

	;

	fn4();
	fn5();
	// c3
	// c4

	;

	fn6();

	// ahead of another comment
	fn7();
	// c5

	;

	// c6
	fn8();

	// two dropped `;`s, a blank after each
	fn9();
	// c7

	;

	;

	fn10();

	// two dropped `;`s, a comment ahead of each
	fn30();
	// c30

	;
	// c31
	;
	fn31();

	// CONTROL: a blank on one side alone
	fn11();
	// c8

	;
	fn12();

	// the first statement of a block
	function f1() {
		// c9

		;

		fn13();
	}

	// the end of a block: the comment closes it, with nothing below to stand apart from
	function f2() {
		fn14();
		// c10

		;
	}
	function f3() {
		fn15();
		/* c11 */

		;

	}

	// ahead of a comment that ends the block
	function f4() {
		fn16();
		// c12

		;

		// c13
	}

	// a switch consequent, a static block, and a namespace
	switch (cond) {
		case 1:
			fn17();
			// c14

			;

			fn18();
		case 2:
			fn32();
			// c32

			;
			// c33
			;
			fn33();
	}
	class C {
		static {
			fn19();
			// c15

			;

			fn20();
		}
	}
	namespace N {
		fn21();
		// c16

		;

		fn22();
	}

	// the end of the program
	fn23();
	// c17

	;
</script>
