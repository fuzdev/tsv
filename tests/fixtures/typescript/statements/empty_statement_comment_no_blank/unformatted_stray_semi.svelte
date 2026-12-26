<script lang="ts">
	// A `;` on a line of its own prints nothing, so its line is no blank line: none is
	// printed where the author wrote none.

	// between a statement and a comment that ends the block
	function f1() {
		fn1()
		;
		// c1
	}
	function f2() {
		const a = 1
		;
		/* c2 */
	}
	const f3 = () => {
		return a
		;
		// c3
	};
	class C {
		static {
			fn2()
			;
			// c4
		}
	}

	// the same below a comment the statement carries
	function f4() {
		fn3() // c5
		;
		// c6
	}
	function f5() {
		fn4()
		// c7
		;
		// c8
	}

	// two `;`s below a comment, the first the statement's own
	fn5()
	// c9
	;
	;
	fn6();
	const b = 2
	/* c10 */
	;
	;
	fn7();

	// a comment between two `;`s
	fn14()
	;
	// c16
	;
	fn15();

	// a switch consequent, where a dropped `;` is enough
	switch (cond) {
		case 1:
			fn8();
			;
		// c11
		case 2:
			fn9()
			// c12
			;
			;
			fn10();
	}
	switch (cond) {
		default:
			fn11();
			;
		// c13
	}

	// CONTROL: a blank the author did write
	function f6() {
		fn12()
		;

		// c14
	}

	// the end of the program
	fn13()
	;
	// c15
</script>
