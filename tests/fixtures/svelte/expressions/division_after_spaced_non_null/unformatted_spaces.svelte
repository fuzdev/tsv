<script lang="ts">
	// A postfix `!` ends no operand of its own however it is spaced: the operand before it does,
	// so the `/` divides, and the scan for the `)` that closes the parameter list reads no regex.
	const a = (x = b ! / 2 + g(1 / 3)) => x;
	const c = (x = b  ! / 2, y = g(d / 3)) => x;
	const e = (x = b ! ! / 2 + g(1 / 3)) => x;
	const f = (x = h() ! / 2 + g(1 / 3)) => x;
	const i = (x = b[0]	! / 2 + g(1 / 3)) => x;
	const j = (x = b /* c */ ! / 2 + g(1 / 3)) => x;
	const k = (x = of ! / 2 + g(1 / 3)) => x;
	const l = (x = {} ! / 2 + g(1 / 3)) => x;

	// A prefix `!` after a header's `)` or a line break starts one: the `/` opens a regex.
	const m = (
		x = () => {
			if (c) ! /[)]/.test(d);
		}
	) => x;
	const n = (
		x = () => {
			a;
			/* c */ ! /[)]/.test(d);
		}
	) => x;
</script>

<!-- the same in a template expression -->
<div>{a ! / 2 + g({ h: 1 / 3 })}</div>
<div>{a.b ! ! / 2 + g({ h: 1 / 3 })}</div>
<div>{x ? { a: b ! / 2 } : 1 / 3}</div>
<div>{{ a: 1 } ! / 2 + g({ h: 1 / 3 })}</div>
<div>{function () {} ! / 2 + g({ h: 1 / 3 })}</div>
<div data-a={a ! / 2 + g({ h: 1 / 3 })}></div>
{#if a ! / 2}text/}{/if}
{#each xs as x (x ! / 2)}/}{/each}

<!-- a prefix `!` after a token that ends no operand starts one: the `/` opens a regex -->
<div>
	{(() => {
		x = ! /}/.test(a);
	})()}
</div>
<div>
	{(() => {
		if (c) ! /}/.test(a);
	})()}
</div>
<div>
	{(() => {
		return ! /}/.test(a);
	})()}
</div>
<div>
	{(() => {
		for (x of ! /}/.exec(y));
	})()}
</div>
<div>
	{(() => {
		a;
		! /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		{
		}
		! /}/.test(b);
	})()}
</div>
<div>
	{(() => {
		a;
		/* c */ ! /}/.test(b);
	})()}
</div>
<div>{a && ! ! /}/.test(b)}</div>
<div>{typeof ! /}/.test(a)}</div>
<div>{(y) => ! /}/.test(a)}</div>
