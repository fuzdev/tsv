<script lang="ts">
	let aaa: unknown;
</script>

<!-- a sequence an own-line directive freezes keeps its pair -->
{#each (
	// prettier-ignore
	aaa  +  bbb, ccc
) as ddd}
	text1
{/each}

<!-- one with a type assertion -->
{#each (
	// prettier-ignore
	eee  +  (fff as T), ggg
) as hhh}
	text2
{/each}
