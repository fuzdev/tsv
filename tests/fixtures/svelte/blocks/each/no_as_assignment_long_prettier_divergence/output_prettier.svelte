<!-- the head at exactly 100 characters stays on one line with the assignment bare, and the body
	drops to its own line -->
{#each (xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx = yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy.zzzzzzzzzzzzz)}
	<p>x</p>
{/each}

<!-- at 101 the assignment breaks after its operator, still bare -->
{#each (xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx = yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy.zzzzzzzzzzzzz)}
	<p>x</p>
{/each}
