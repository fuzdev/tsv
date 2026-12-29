<!-- a head that fits at 100 stays on its line -->
{#each fn(aaaaaaaa).bbbbbbbb(dddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeee, ffffffffffff) as x}
	<p>{x}</p>
{/each}

<!-- at 101 the last call's arguments break and the clause and `}` continue their `)` -->
{#each fn(aaaaaaaa).bbbbbbbb(
	dddddddddddddddddddddddd,
	eeeeeeeeeeeeeeeeeeeeeeee,
	fffffffffffff
) as x}
	<p>{x}</p>
{/each}

{#if !fn(aaaaaaaa).bbbbbbbb(
	dddddddddddddddddddddddd,
	eeeeeeeeeeeeeeeeeeeeeeee,
	fffffffffffffffffff
)}
	<p>text</p>
{/if}

{#key new A().bbbbbbbb(
	dddddddddddddddddddddddd,
	eeeeeeeeeeeeeeeeeeeeeeee,
	ffffffffffffffffffffffff
)}
	<p>text</p>
{/key}

<!-- the array the chain starts from breaks: its `]` opens the last line, which is continued too -->
{#each [
	'aaaaaaaaaaaaaaaaaaaaaaaaaaaa',
	'bbbbbbbbbbbbbbbbbbbbbbbbbbbb',
	'cccccccccccccccccccccccccccc'
].concat(d) as x}
	<p>{x}</p>
{/each}

<!-- control: a chain broken one call per line ends one indent in, so the clause and `}` drop -->
{#each a
	.b()
	.c()
	.map((x) => {
		return x;
	})
as y}
	<p>{y}</p>
{/each}

{#if a
	.b()
	.c()
	.some((x) => {
		return x;
	})
}
	<p>text</p>
{/if}

<!-- control: a frozen head prints its lines as authored, so none is read as a closer's -->
{#if
	// prettier-ignore
	a.b().c(
  1
)
}
	<p>text</p>
{/if}
