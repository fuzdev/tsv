<script lang="ts">
	// A sole argument: the hug's first line at exactly 100 holds; at 101 the argument breaks out
	// and the chain takes its own layout, every head on a line of its own
	fnaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(({ a }) => async (b) => {
		go();
	});
	fnaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
		({ a }) =>
			async (b) => {
				go();
			}
	);

	// the last of several arguments
	fn('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', ({ a }) => async (b) => {
		go();
	});
	fn(
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
		({ a }) =>
			async (b) => {
				go();
			}
	);

	// under `new`
	new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(({ a }) => async (b) => {
		go();
	});
	new Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
		({ a }) =>
			async (b) => {
				go();
			}
	);

	// a member call's sole argument
	a.fnaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(({ a }) => async (b) => {
		go();
	});
	a.fnaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
		({ a }) =>
			async (b) => {
				go();
			}
	);

	// a member call's last argument
	a.fn('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', (a): R => (b) => {
		go();
	});
	a.fn(
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
		(a): R =>
			(b) => {
				go();
			}
	);

	// a member call's last argument with plain heads, which stay on one line at 101
	a.fn('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', (a) => async (b) => {
		go();
	});
	a.fn(
		'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
		(a) => async (b) => {
			go();
		}
	);
</script>
