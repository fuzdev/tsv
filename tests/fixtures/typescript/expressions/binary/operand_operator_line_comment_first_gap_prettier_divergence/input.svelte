<script lang="ts">
	// A line comment in a chain's FIRST operand→operator gap forces the operator down
	// into the continuation indent, the same place a later gap's forced-down operator
	// lands, never at the chain's own column. Prettier relocates the comment past the
	// operator.

	// an all-hug chain: the continuation is otherwise flat, so the forced line asks for
	// the indent on its own
	const a = b // c
		?? [1];
	const d = e.f.g // c
		?? { k: 1 };
	const h = i // c
		?? [1] ?? [2];
	const j = k // c
		> l && { x: 1 } && { y: 2 };
	fn(
		x,
		a // c
			|| [1]
	);

	// an own-line comment, two comments, a block then a line comment, a blank line above
	const m = n
		// c
		?? [1];
	const o = p // c1
		// c2
		?? [1];
	const q = r /* c1 */ // c2
		?? [1];
	const s = t

		// c
		?? [1];

	// a later gap commented too: both forced-down operators share the indent
	const u = v // c1
		?? [1] // c2
		?? [2];

	// a later gap alone commented: the forced line asks for the same indent
	x = y ?? [1] // c
		?? [2];

	// a continuation-indent chain that is not all-hug: the operator lands with the
	// later operators rather than one level out
	fn(
		a // c
			+ b +
			d
	);
	x = (a // c
		&& b) as T;
	x =
		y +
		(a // c
			?? b ??
			d);
	x = [
		a // c
			?? b ??
			d
	];
	a // c
		?? b ??
		d;

	// controls: flat-style positions, where the continuation shares the head's column
	const w =
		a // c
		?? b;
	w =
		a // c
		|| b;
	const g = () =>
		a // c
		&& b;
	if (
		a // c
		?? b
	) {
	}
	function f() {
		return (
			a // c
			?? b ??
			d
		);
	}

	// a nested chain takes its own continuation indent even under a flat parent
	if (
		a // c
			> b &&
		c
	) {
	}

	// a leading relational operator keeps its gap's block comment ahead of it
	fn(a < b, c /* x */ > d);
</script>
