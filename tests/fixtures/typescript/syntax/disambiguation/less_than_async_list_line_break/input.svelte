<script lang="ts">
	// A call with type arguments behind a bar
	const s1 = (a < B) | (async<C>(d) > e);

	// In an index
	const s2 = (a < B[async<C>]) > d;
	const s3 = (a < B[async<C>(d)]) > e;
	const s4 = (a < B[C | async<D>(e)]) > f;

	// Any other name reads the same
	const s5 = (a < B) | (c<C>(d) > e);

	// Without a list behind the name
	const s6 = a<B | async>(d);
</script>
