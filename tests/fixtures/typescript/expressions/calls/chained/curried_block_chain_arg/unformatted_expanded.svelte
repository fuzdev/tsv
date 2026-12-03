<script lang="ts">
	// A block-terminal curried chain hugged as a member call's sole argument keeps its heads on
	// the callee's line however they are spelled, exactly as under a plain callee
	a.fn(({ a }) =>
		async (b) => {
			go();
		});
	a.fn((a) =>
		async (b): Promise<void> => {
			go();
		});
	a.fn(<T extends A>(a: T) =>
		(b) => {
			go();
		});
	a.b().fn(({ a }) =>
		(b) =>
		(c) => {
			go();
		});
	const x = a.fn(() =>
		async (b: unknown): Promise<never> => {
			go();
		});
	fn(1)(({ a }) =>
		async (b) => {
			go();
		});

	// As the last of several arguments the chain hugs too, whether or not a head breaks it
	a.fn(
		'a',
		(a) => async (b) => {
			go();
		}
	);
	a.fn(
		'a',
		({ a }) =>
			async (b) => {
				go();
			}
	);
	a.b().fn(
		'a',
		(a) => (b) => (c) => {
			go();
		}
	);
	a.b().fn(
		'a',
		(a = 1) =>
			(b) => {
				go();
			}
	);
	a.fn(
		'a',
		(a) => /* c */ async (b) => {
			go();
		}
	);

	// a break-forcing chain nested in the hugged body hugs its own call the same way
	a.fn(
		'a',
		(a) => (b) => {
			h('a', ({ c }) =>
				(d) => {
					go();
				});
		}
	);

	// controls: a plain-head sole argument already hugs, and a non-block terminal does not hug
	a.fn((a) => async (b) => {
		go();
	});
	a.fn(
		'a',
		({ a }) =>
			(b) =>
				b
	);
</script>
