<script lang="ts">
	// A block comment written last inside a binary chain's stripped operand shell, where that `)`
	// ends a `return` / `throw` argument, an `export default` value or a class field's value,
	// trails the statement past its `;` in one pass.
	function f() {
		return (a && b /* c */);
	}

	function g() {
		return a && (b || c /* d */);
	}

	function h() {
		throw a + (b /* c */);
	}

	function k() {
		return a && (b || (c /* m
		n */));
	}

	function l() {
		return a + (b /* c */);
		z();
	}

	// A comment written after the shell stays behind the one inside it.
	function o() {
		return a + (b /* c */) /* d */;
	}

	// A pair the operator requires stays in the output.
	function r() {
		return a + (b as T /* c */);
	}

	// At the width: an argument that fits trails the comment past the `;`, and one that breaks
	// prints the pair and keeps the comment inside it.
	function m() {
		return aaaa && (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb /* c */);
	}

	function n() {
		return aaaa && (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb /* c */);
	}

	class A {
		p = a + (b /* c */);

		static q = a && (b || (c /* d */));

		r = a + (b /* m
		n */);

		s = a + (b /* c */) /* d */;

		t = a + (b /* c */); // e

		u: T = a + (b /* c */);

		// At the width, a field that fits stays flat and one that breaks hangs its value.
		v = aaaa + (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb /* c */);

		w = aaaa + (bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb /* c */);
	}

	export default a + (b /* c */);
</script>
