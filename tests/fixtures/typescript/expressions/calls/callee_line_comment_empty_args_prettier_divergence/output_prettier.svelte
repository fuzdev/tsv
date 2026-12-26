<script lang="ts">
	// line comment between the callee and an empty argument list
	call // c1
	();

	// `new` with an empty argument list
	new Foo // c2
	();

	// after explicit type arguments
	call<A> // c3
	();

	// two stacked line comments
	call // c4
	// c5
	();

	// a multi-line block behind the `//`: a block after it stays ahead of the `()`
	call // c21
	/* c22
		   c22 */
	/* c23 */
	();

	// optional call, plain callee — the comment stays before `?.`
	call // c6
	?.();

	// optional call, member callee — the comment stays before `?.`
	obj
		.m // c7
		?.();

	// member callee — the chain stays flat
	a
		.b // c8
		();

	// longer chain, same gap
	foo
		.bar()
		.baz()
		.qux // c9
		();

	// a block comment does not end its line, so it stays inline
	call /* c10 */();

	// a block comment in an optional call stays before `?.`, glued to it
	call /* c11 */?.();

	obj
		.m /* c12 */
		?.();

	// awaited as an assigned value, which hangs under the `=`
	const v =
		await call // c13
		();

	// the same with a call behind it
	v =
		await call // c14
		().a();

	v =
		!call // c15
		().a();

	v =
		await call! // c16
		().a();

	v =
		await a.b! // c18
		();

	v =
		await f() // c19
		();

	// an optional chain in its own parentheses hangs too
	v =
		await (a?.b) // c20
		();

	// a curried callee with a call behind it stays on the `=` line, as a member callee does
	v = await f(k)() // c17
		.a();
</script>
