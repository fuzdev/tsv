<script lang="ts">
	// A frozen comparison left open ahead of the body: the pair is around all of the frozen text
	fn(
		// prettier-ignore
		(a  <  b),
		() => {
			return (x, y);
		},
		c > (d, e)
	);
	fn(
		// prettier-ignore
		(f  &&  a < b),
		() => {
			return (x, y);
		},
		c > (d, e)
	);
	fn(
		// prettier-ignore
		(f  =  a < b),
		() => {
			x;
		},
		c > (d, e)
	);
	const a1 = [
		// prettier-ignore
		(()  =>  a < b),
		() => {
			return (x, y);
		},
		c > (d, e)
	];
	// Frozen below the element
	fn(
		f =
			// prettier-ignore
			(g  &&  a < b),
		() => {
			return (x, y);
		},
		c > (d, e)
	);
	// The author's own pair in the frozen text ends the list
	fn(
		// prettier-ignore
		f  &&  (a < b),
		() => {
			return (x, y);
		},
		c > (d, e)
	);
	// A frozen `>` keeps the pair behind it, which ends the list
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		// prettier-ignore
		c  >  (d)
	);
	fn(
		(a < b),
		() => {
			return (x, y);
		},
		() =>
			// prettier-ignore
			c  >  (d, e)
	);
	// A frozen `>` ahead of a name ends none
	fn(
		a < b,
		() => {
			return (x, y);
		},
		// prettier-ignore
		c  >  d
	);
</script>
