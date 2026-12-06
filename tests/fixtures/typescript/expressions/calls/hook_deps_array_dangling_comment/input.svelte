<script lang="ts">
	// A comment dangling on the callback or the deps array is a comment on that argument
	// (prettier's `hasComment`), so the hook layout declines and every argument breaks out —
	// as it does for a comment leading the callback
	useEffect(
		(/* c */) => {
			a();
		},
		[x]
	);
	useEffect(
		() /* c */ => {
			a();
		},
		[x]
	);
	useEffect(
		() => {
			a();
		},
		[/* c */]
	);
	useEffect(
		/* c */ () => {
			a();
		},
		[x]
	);

	// CONTROL: a comment on an element of the deps array is the element's, not the array's
	useEffect(() => {
		a();
	}, [/* c */ x]);
</script>
