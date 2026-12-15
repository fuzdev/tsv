<script lang="ts">
	// At 100 the returned arrow stays on one line.
	fn(() => {
		return (a: A) => fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});

	// At 101 the arrow breaks after `=>` and indents its body; its parameters stay inline.
	fn(() => {
		return (a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});

	// A function callback.
	fn(function () {
		return (a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});

	// The last of several arguments.
	fn(a, () => {
		return (a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});

	// The first argument.
	fn(() => {
		return (a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	}, a);

	// `new`.
	new A(() => {
		return (a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});

	// A member chain.
	obj.fn1(1).fn2(() => {
		return (a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});

	// A rune.
	const c = $derived.by(() => {
		return (a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});

	// An expression statement and a `throw` holding the arrow.
	fn(() => {
		(a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});
	fn(() => {
		throw (a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});

	// Nested in a `try` block and a `do` body.
	fn(() => {
		try {
			return (a: A) =>
				fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		} finally {
			f();
		}
	});
	fn(() => {
		do {
			return (a: A) =>
				fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		} while (cond);
	});

	// Nested in a function declaration.
	fn(() => {
		function g() {
			return (a: A) =>
				fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		}
	});

	// A body that breaks too: the parameters still stay inline.
	fn(() => {
		return (a: A) =>
			fn1([
				aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
				bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
				cccccccccccccccccccccccccccc
			]);
	});

	// Controls: a declaration, and a `return` nested in an `if`.
	fn(() => {
		const f = (a: A) =>
			fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
	});
	fn(() => {
		if (cond) {
			return (a: A) =>
				fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
		}
	});
</script>

<!-- A template expression. -->
{fn(() => {
	return (a: A) =>
		fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb);
})}
