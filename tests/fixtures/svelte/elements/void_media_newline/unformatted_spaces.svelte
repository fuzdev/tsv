<!--
	`<source />` and `<track />` render nothing, so an authored newline beside one is not a spelling
	of a rendered space and holds, as beside a `<br />`: each owns its line, and BOUNDS a run without
	sterilizing it. Both formatters hold every authoring below, and neither element ever FORCES a
	break: the space and glued spellings stay as authored.
-->

<!-- newline before the fallback text -->
<video>
	<source src="a" />
	<track src="a" />
	text1   text2   text3
</video>
<audio>
	<source src="a" />
	<source src="b" />
	text1   text2   text3
</audio>

<!-- newline after the text, and on both sides -->
<video>
	text1   text2   text3
	<track src="a" />
</video>
<video>
	text1   text2
	<source src="a" />
	text3   text4
</video>

<!-- each bounds a run: the runs on either side are ordinary fills -->
<video>
	<source src="a" />
	text1   text2   <a href="/path">inline1</a>   text3
	<track src="a" />
	<a href="/path">inline2</a>   text4   text5
	<track src="b" />
	{expr}   text6
</video>

<!-- between an expression tag, a component or an inline element and the text of its run -->
<video>
	{expr}
	<source src="a" />
	text1   text2
</video>
<Comp>
	text1   text2   <span>inline1</span>
	<track src="a" />
	text3
</Comp>

<!-- beside a control-flow block -->
<video>
	<source src="a" />
	{#if cond}
		{expr}
	{/if}
	<track src="a" />
	text1   text2   text3
</video>

<!-- an inline parent -->
<span>
	text1   text2
	<source src="a" />
	text3   text4
</span>

<!-- no text: one per line -->
<picture>
	<source srcset="a" />
	<source srcset="b" />
	<img src="a" alt="b" />
</picture>

<!-- an `{#each}` of them in front of the fallback text -->
<video>
	{#each items as item}
		<source src={item} />
	{/each}
	text1   text2   text3
</video>

<!-- control: the space spelling stays as authored -->
<video>
	<source src="a" />   text1   text2   <track src="a" />   text3
</video>
<video><source src="a" />   text1   text2</video>

<!-- control: the glued spelling stays glued, so no whitespace is added -->
<video>
	<source src="a" />text1   text2<track src="a" />
	text3   text4
</video>
<video><source src="a" />text1   text2<track src="a" /></video>

<!-- control: nothing moves where whitespace is rendered -->
<pre><source src="a" />
text1 text2
<track src="a" /> text3</pre>
