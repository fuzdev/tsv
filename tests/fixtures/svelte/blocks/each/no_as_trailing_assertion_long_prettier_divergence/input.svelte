<script lang="ts">
	let xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx: unknown;
</script>

<!-- the head at exactly 100 characters stays on one line, the pair around the assertion
	included, and the body drops to its own line -->
{#each () => (xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx as Aaaaaaaaaaaaaaa)}
	<p>x</p>
{/each}

<!-- at 101 the head breaks after the arrow, and the assertion keeps its pair on its own line -->
{#each () =>
	(xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx as Aaaaaaaaaaaaaaa)
}
	<p>x</p>
{/each}

<!-- an arrow body's conditional broken across lines prints bare, and the arrow in its alternate
	keeps the pair around the assertion -->
{#each () =>
	cccccccccccccccccccccccccccccc
		? dddddddddddddddddddddddddddddd
		: () => (xxxxxxxxxxxxxxxxxxxxxxxx as Aaaa)
}
	<p>x</p>
{/each}
