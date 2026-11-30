<!-- a plain `this` keeps its character references as written -->
<svelte:element this="d&#105;v" />
<svelte:element this="d&#x69;v" />
<svelte:element this="d&#105v" />
<svelte:element this="a&amp;b" />
<svelte:element this="&eacute" />
<!-- decoded, the text would be another reference, or an expression -->
<svelte:element this="&amp;lt;" />
<svelte:element this="&#123;x}" />
<!-- the braced form is an expression, where the text is no reference -->
<svelte:element this={`d&#105;v`} />
