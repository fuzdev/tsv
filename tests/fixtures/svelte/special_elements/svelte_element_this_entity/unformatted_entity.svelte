<!-- a character reference in a plain `this`: the parse keeps its source spelling in `raw` -->
<svelte:element this="d&#105;v" />
<svelte:element this="d&#x69;v" />
<svelte:element this='d&#105v' />
<svelte:element this=d&#105;v />
<svelte:element this="a&amp;b" />
<svelte:element this="&eacute" />
