<script  lang="&#116;s" >
	// The one reader that must NOT decode is Svelte's own TypeScript test, a regex over the
	// raw `lang` bytes: to the oracle this script is JavaScript, so expected.json carries
	// vanilla acorn's import shape (`attributes` present, no `importKind`). tsv's wire is
	// one module shape either way.
	import a  from 'b';
</script>

<!-- The `lang` / `type` gate reads the attribute's DECODED value, so an entity-spelled one
	routes exactly like its plain spelling. -->

<!-- `lang="&#104;tml"` decodes to `html`, so the body formats as markup -->
<template  lang="&#104;tml" >
	<div   >text</div>
</template>

<!-- `type="text&#47;html"` decodes to `text/html`, whose `text/` prefix strips to `html` -->
<template  type="text&#47;html" >
	<div   >text</div>
</template>

<!-- `lang="&#99;ss"` decodes to `css`, so the stylesheet formats as CSS -->
<style  lang="&#99;ss" >
	div {
		color:   red;
	}
</style>
