<script lang="ts">
	// An own-line comment, or a `//` run, written last inside a stripped shell down a `return` /
	// `throw` argument's right edge holds the pair the statement hangs the argument in, as one
	// written inside the argument's own shell does, in one pass.
	function f() {
		return (
			a +
			b
			// c
		);
	}

	function g() {
		throw (
			a &&
			(b ||
				c) // c1
				// c2
		);
	}

	function h() {
		return (
			a +
			b /* c */ // d
		);
	}

	// A lone `//`, and one with a block written after the `)`, keep the order they were written in.
	function l() {
		return (
			a +
			b // c
		);
	}

	function m() {
		return (
			a +
			b // c1
		); /* t */
	}

	function n() {
		return (
			a +
			b
			// c
		); // e
	}

	function o() {
		return (
			a +
			b
			// c
		); /* e */
	}

	function k() {
		if (t)
			return (
				a +
				b
				// c
			);
		if (u)
			throw (
				a +
				b
				/* c */
			);
		z();
	}
</script>
