<script lang="ts">
	// The hugged `<>` of a nullable union whose member must break, in every type-argument list.

	// a `new` expression, a tagged template, an instantiation expression
	const a = new Map<Array<{
		b: string;
	}> | null>();
	fn<Array<{
		b: string;
	}> | null>`x`;
	const c = fn<Array<{
		b: string;
	}> | null>;

	// a type reference: a type alias, an annotation, a return type
	type A = B<Array<{
		b: string;
	}> | null>;
	let d: B<Array<{
		b: string;
	}> | null>;
	function fn1(): Promise<Array<{
		b: string;
	}> | null> {}

	// a class's and an interface's heritage
	class C extends D<Array<{
		b: string;
	}> | null> {}
	interface E extends F<Array<{
		b: string;
	}> | null> {}

	// a member chain, an awaited call in an arrow body
	x = a
		.b<Array<{
			b: string;
		}> | null>(null)
		.c.d<E>()
		.f();
	const fn2 = async () =>
		await fn<Array<{
			b: string;
		}> | null>(null);
</script>

{fn<Array<{
	b: string;
}> | null>(x)}

{#if a}
	{@const e = fn<Array<{
		b: string;
	}> | null>(null)}
	<button
		onclick={() =>
			fn<Array<{
				b: string;
			}> | null>(null)}
	>
		{e}
	</button>
{/if}
