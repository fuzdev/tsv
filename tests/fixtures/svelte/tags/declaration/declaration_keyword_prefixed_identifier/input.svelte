<script>
	let const_length = 1;
	let let_x = 2;
	let const1 = 3;
	let const$ = 4;
	let let$ = 5;
	let const·x = 6;
	let let‌x = 7;
	let constant = 8;
	let letter = 9;
	let x = true;
</script>

<!-- a name that merely starts with `const` / `let` is an expression, not a declaration -->
<p>{const_length}</p>
<p>{let_x}</p>
<p>{const1}</p>
<p>{const$}</p>
<p>{let$}</p>
<p>{const·x}</p>
<p>{let‌x}</p>
<p>{constant}</p>
<p>{const_length + let_x}</p>
<p>{constant}{letter}</p>
{#if x}
	{@const y = const_length}
	{const z = let_x}
	<p>{y}{z}</p>
{/if}
