<script lang="ts">
	// `??` takes no bare `||` / `&&` operand on either side: a CoalesceExpression joins a
	// CoalesceExpressionHead and a BitwiseORExpression, so each mix is legal only with its
	// parens (see input_invalid_*). A same-operator chain, a bitwise operand and a
	// conditional test are no mix.
	const a1 = (a ?? b) || c;
	const a2 = a ?? (b || c);
	const a3 = (a || b) ?? c;
	const a4 = (a && b) ?? c;
	const a5 = a ?? (b && c);
	const a6 = (a ?? b) && c;
	const a7 = a ?? b ?? c;
	const a8 = a ?? b | c;
	const a9 = a | b ?? c;
	const a10 = (a ?? b) ? c : d;
	const a11 = a || b ? c : d;
	const a12 = (a ?? (b as T)) || c;
</script>

<p>{(x ?? y) || z}</p>
<p title={x ?? (y && z)}></p>
{#if (x || y) ?? z}{/if}
