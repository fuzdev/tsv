<script>
	let { a, b, c, d, e, fn } = $props();
</script>

{a ? (b ? c : (d) => e) : fn}
{a ? (b, c) : (d) => e}

<button
	onclick={() => {
		switch (a) {
			case b:
				(c) => d;
			case fn(async(b)):
			case async(b):
				(c) => d;
			case b ? c : (d) => e:
				(d) => e;
		}
	}}
	onfocus={function* () {
		a ? yield b : (c) => d;
		a ? yield* b : (c) => d;
	}}
>
	{a}
</button>
