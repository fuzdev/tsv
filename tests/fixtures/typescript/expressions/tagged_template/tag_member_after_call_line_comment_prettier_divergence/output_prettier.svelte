<script lang="ts">
	// a comment behind a call stays ahead of the member that is a template's tag
	const a = fn() // c1
	.tag`x`;
	fn() // c2
	.tag`x`;
	const b = fn() // c3
	.tag<T>`x`;
	const c = fn(
		d
	)() // c4
	.tag`x${e}`;

	// under a prefix operator
	const f =
		!fn() // c5
		.tag`x`;
	const g =
		typeof fn() // c6
		.tag`x`;

	// with more behind the template
	const h =
		fn() // c7
		.tag`x`();
	const i =
		fn() // c8
		.tag`x`.b;

	// in a list, and in an arrow body
	fn2(
		fn() // c9
		.tag`x`,
		b
	);
	const j = () =>
		fn() // c10
		.tag`x`;

	class C {
		#tag;
		k = fn() // c11
		.#tag`x`;
	}

	// a template that spans lines
	const m = fn() // c12
	.tag`x
y`;

	// the author's parens around the call, or around the tag
	const n = fn() // c13
	.tag`x`;
	const o = fn() // c14
	.tag`x`;

	// a call behind the template
	const p =
		fn() // c15
		.tag`x`.b();

	// CONTROL: a comment behind the tag itself
	const l = fn().tag // c16
	`x`;

	// CONTROL: behind a member of its own
	const q = fn()
		.a // c17
	.tag`x`;

	// a template in the tag's own head
	const r = fn()`t`() // c18
	.a`x`;
</script>
