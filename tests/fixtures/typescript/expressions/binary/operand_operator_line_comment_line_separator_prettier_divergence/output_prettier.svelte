<script lang="ts">
	// arithmetic
	x =
		a + // c1
		b;
	x =
		a - // c2
		b;
	x =
		a * // c3
		b;
	x =
		a / // c4
		b;
	x =
		a % // c5
		b;
	x =
		a ** // c6
		b;

	// shift
	x =
		a << // c7
		b;
	x =
		a >> // c8
		b;
	x =
		a >>> // c9
		b;

	// relational
	x =
		a < // c10
		b;
	x =
		a > // c11
		b;
	x =
		a <= // c12
		b;
	x =
		a >= // c13
		b;

	// equality
	x =
		a == // c14
		b;
	x =
		a != // c15
		b;
	x =
		a === // c16
		b;
	x =
		a !== // c17
		b;

	// bitwise
	x =
		a & // c18
		b;
	x =
		a ^ // c19
		b;
	x =
		a | // c20
		b;

	// logical
	x =
		a && // c21
		b;
	x =
		a || // c22
		b;
	x =
		a ?? // c23
		b;

	// keyword
	x =
		a in // c24
		b;
	x =
		a instanceof // c25
		b;

	// the comment glued to the operand, and set off from it
	x =
		a + // c26
		b;
	x =
		a && // c27
		b;

	// a block comment ahead of the line comment, below it, and past the operator
	x =
		a /* c28 */ && // c29
		b;
	x =
		a && // c30
		/* c31 */
		b;
	x =
		a && // c32
		/* c33 */ b;

	// later gaps of a chain
	x =
		a &&
		b && // c34
		d;
	x =
		a && // c35
		b && // c36
		d;

	// an operand's kept pair, the comment inside it and behind it
	x =
		(a as T) || // c37
		b;
	x =
		(a as T) || // c38
		b;
	x =
		(a + b) * // c42
		d;

	// a condition, a `for` head and an operand of `return`
	if (
		a || // c39
		b
	) {
	}
	for (
		;
		a < // c40
		b;
	) {}
	function fn() {
		return (
			a + // c41
			b
		);
	}
</script>
