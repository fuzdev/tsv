<script lang="ts">
	// A curried chain whose terminal is a ternary is not hugged by a member call: the call breaks
	// its argument out exactly as a plain call does. A head that breaks the chain does it at any
	// width
	a.fn(
		({ a }) =>
			(b) =>
				b ? c : d
	);
	a.b().fn(
		(a = 1) =>
			(b) =>
				b ? c : d
	);
	fn(1)(
		({ a }) =>
			(b) =>
				b ? c : d
	);
	a.fn(
		(({ a }) =>
			(b) =>
				b ? c : d) as T
	);
	a.fn(
		({ a }) =>
			(b) =>
			(c) =>
				b ? c : d
	);
	fn(
		({ a }) =>
			(b) =>
				b ? c : d
	);

	// plain heads: flat at exactly 100, broken out at 101
	a.fnaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa((a) => (b) => (b ? c : d));
	a.fnaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
		(a) => (b) => (b ? c : d)
	);
	fnaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa((a) => (b) => (b ? c : d));
	fnaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa(
		(a) => (b) => (b ? c : d)
	);
</script>
