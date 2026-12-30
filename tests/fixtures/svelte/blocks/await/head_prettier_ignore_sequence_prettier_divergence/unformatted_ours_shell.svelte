<script lang="ts">
	let a;
</script>

<!-- a frozen sequence keeps its pair ahead of `then`, as it does ahead of `as` -->
<pre>{#await (
	// prettier-ignore
	a  +  b, f<T>
) then c}{c}{/await}</pre>

<p>
	{#await (
		// prettier-ignore
		a  +  b, f<T>
	) then c}
		{c}
	{/await}
</p>

<pre>{#each (
	// prettier-ignore
	a  +  b, f<T>
) as c}{c}{/each}</pre>
