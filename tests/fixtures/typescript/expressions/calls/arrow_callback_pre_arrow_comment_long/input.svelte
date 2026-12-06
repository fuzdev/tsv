<script lang="ts">
	// a comment between an arrow callback's signature and its `=>` is the arrow's own, so when
	// the body breaks below the `=>` the call's `)` stays on the body's last line — prettier
	// drops it to a line of its own only for an arrow carrying no comment

	// the `=>` line at exactly 100 columns keeps the body hug
	fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, (a) /* c */ =>
		call(a, bbbbbbbbbbbbbbbbbbbbb));

	// one column more breaks every argument out
	fn(
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
		(a) /* c */ => call(a, bbbbbbbbbbbbbbbbbbbbb)
	);

	// a lone argument, a ternary body, a return type, a comment in an empty parameter list
	fn(() /* c */ =>
		callcallcallcallcallcallcallcallcallcall(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa));
	fn(aaaaaaaaaaaa, () /* c */ =>
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ? bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb : c);
	fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, (a): T /* c */ =>
		call(a, bbbbbbbbbbbbbbbb));
	fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, (/* c */) =>
		call(bbbbbbbbbbbbbbbb));

	// a `new` expression and a member chain take the same path
	new Comp(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, (a) /* c */ =>
		call(a, bbbbbbbbbbb));
	x.fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, (a) /* c */ =>
		call(a, bbbbbbbbbbb));

	// an own-line comment ahead of the body breaks the gap the same way, and the `)` still stays
	// on the body's last line — a plain call, a lone argument, a chain, `new`, a comment in an
	// empty parameter list
	fn(x, () /* c */ =>
		// d
		call(1));
	fn(() /* c */ =>
		// d
		call(1));
	x.fn(x, () /* c */ =>
		// d
		call(1));
	new Comp(() /* c */ =>
		// d
		call(1));
	fn(x, (/* c */) =>
		// d
		call(1));

	// the comment-free arrow drops the `)` to its own line
	fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, (a) =>
		call(a, bbbbbbbbbbbbbbbbbbbbb)
	);
</script>
