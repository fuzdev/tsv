<!-- Line comment after the tag name, no attributes: stays there (prettier moves it down a line) -->
<div   // c
></div>

<!-- Own-line comment in an empty attribute list: keeps its own line -->
<div
	   // c
></div>

<!-- Inline block comment, no attributes: stays inline -->
<div    /* c */   ></div>

<!-- Own-line block comment: keeps its own line (prettier pulls it inline) -->
<div
	   /* c */
></div>

<!-- Consecutive block comments keep their order -->
<div   /* c1 */   /* c2 */  ></div>

<!-- Element with content: the comment is in the open tag -->
<div  /* c */  >text</div>

<!-- A `//` breaks the open tag, so the content goes block-style with it -->
<div   // c
>
	text
</div>

<!-- Self-closing component -->
<Comp   /* c */   />

<!-- Line comment on a self-closing component: `/>` drops to the next line -->
<Comp   // c
/>

<!-- Void element -->
<input  /* c */  />

<!-- Special element with no `this` binding -->
<svelte:head  /* c */  ></svelte:head>

<!-- Special element, self-closing, line comment (prettier moves it to its own line) -->
<svelte:window   // c
/>

<!-- Slot -->
<slot   /* c */   />

<!-- A mixed run in one gap: the block stays inline, the `//` forces the break (prettier splits) -->
<div   /* c1 */   // c2
></div>

<!-- Whitespace-sensitive elements (their own printer) keep the comment too -->
<pre   /* c */   >text</pre>

<textarea   /* c */   ></textarea>
