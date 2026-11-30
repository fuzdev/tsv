<!-- a plain `this` keeps its character references as written -->
<svelte:element this="div" />
<svelte:element this="div" />
<svelte:element this="div" />
<svelte:element this="a&b" />
<svelte:element this="é" />
<!-- decoded, the text would be another reference, or an expression -->
<svelte:element this="&lt;" />
<svelte:element this="{x}" />
<!-- the braced form is an expression, where the text is no reference -->
<svelte:element this={`d&#105;v`} />
