<script lang="ts">
	interface A {
		a: string;
	}
	interface B {
		b: string;
	}
	let xs: unknown;
	let ys: A[];
	let n: unknown;
	let cond: boolean;
</script>

<!-- the head expression goes on past an assertion: the binding is the `as` that ends it -->
{#each (xs as A[]) ?? [] as item}
	<div>{item.a}</div>
{/each}

{#each (xs as A[]) ?? ys as item}
	<div>{item.a}</div>
{/each}

<!-- ...with an index and a key -->
{#each (xs as A[]) || [] as item, i (item.a)}
	<div>{i}: {item.a}</div>
{/each}

<!-- an arithmetic operator, and a conditional's alternate -->
{#each (n as number) / 2 as item}
	<div>{item}</div>
{/each}

{#each cond ? (xs as A[]) : [] as item}
	<div>{item.a}</div>
{/each}

<!-- a later assertion in the expression, and a chain of three -->
{#each ((n as number) / 2) as number as item}
	<div>{item}</div>
{/each}

{#each (xs as A[]) ?? (ys as A[]) ?? [] as item}
	<div>{item.a}</div>
{/each}

<!-- a destructuring default is a pattern, never a type -->
{#each (xs as A[]) ?? [] as { a = 'b' }}
	<div>{a}</div>
{/each}

<!-- no `as` ends the expression: no binding -->
{#each (xs as A[]) ?? []}
	<div>text</div>
{/each}

{#each (xs as A[]) ?? ([] as A[] satisfies B[])}
	<div>text</div>
{/each}

{#each (xs as A[]) ?? [], i}
	<div>{i}</div>
{/each}

{#each cond ? (xs as A[]) : ys}
	<div>text</div>
{/each}
