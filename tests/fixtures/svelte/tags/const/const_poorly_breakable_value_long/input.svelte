<script lang="ts">
	let { aaaaaaa, cond } = $props();
</script>

{#if cond}
	<!-- A poorly breakable value breaks after the `=`: a call with no arguments, a member chain -->
	{@const a1 =
		aaaaaaa.bbbbbbb()
			.qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	{@const a2 =
		aaaaaaa.bbbbbbb.ccccccc
			.qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	<!-- the no-argument call at 100 chars stays inline, at 101 it breaks after the `=` -->
	{@const c1 = aaaaaaa.bbbbbbb().qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	{@const c2 =
		aaaaaaa.bbbbbbb().qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	<!-- under `await`, a unary operator, an optional link, or a non-null assertion -->
	{@const a3 =
		await aaaaaaa.bbbbbbb(c)
			.qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	{@const a4 =
		!aaaaaaa.bbbbbbb(c)
			.qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	{@const a5 =
		aaaaaaa?.bbbbbbb(
			c
		).qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	{@const a6 =
		aaaaaaa.bbbbbbb(
			c
		).qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq!}
	<!-- a call head, a computed member, a destructuring target -->
	{@const a7 =
		aaaaaaa(
			c
		).qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	{@const a8 =
		aaaaaaa.bbbbbbb(c)[
			qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq
		]}
	{@const { b1, b2 } =
		aaaaaaa.bbbbbbb(
			c
		).qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	<!-- a template literal never breaks after the `=` -->
	{@const a9 = `ttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttt`}
	<!-- a complex destructuring target breaks, the value stays on the `=` line -->
	{@const {
		d1,
		d2: d3,
		d4 = 1
	} = aaaaaaa.bbbbbbb(
		c
	).qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq}
	{a1}{a2}{a3}{a4}{a5}{a6}{a7}{a8}{a9}{b1}{b2}{c1}{c2}{d1}{d3}{d4}
{/if}
