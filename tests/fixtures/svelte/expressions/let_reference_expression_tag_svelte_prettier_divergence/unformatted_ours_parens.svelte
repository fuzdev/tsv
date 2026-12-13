<script lang="ts">
</script>

<!--
	A `let` that leads an expression tag keeps its pair: bare, `{let` opens a declaration tag
-->
<p>{((let))}</p>
<p>{((let) + 1)}</p>
<p>{(let)(1)}</p>
<p>{((let).a)}</p>
<p>{(let)[0]}</p>
<p>{((let) ? a : b)}</p>
<p>{(let)`text`}</p>
<p>{((let) as A)}</p>
<p>{((let))!}</p>
<title>{ (let) }</title>
<p>{((let)++)}</p>
<p>{((let)?.a)}</p>
<p>{((let) satisfies A)}</p>
<p>{(let /* c */)}</p>
<pre>{((let))}</pre>

<!-- not leading the tag, `let` needs no pair -->
<p>{a + (let)}</p>
<p>{fn((let))}</p>
<p>{/* c */ (let)}</p>
<div title={(let)}></div>
<textarea>{(let)}</textarea>
{#if (let)}text{/if}
<p>{(let) = 1}</p>
<p>{((let), a)}</p>
