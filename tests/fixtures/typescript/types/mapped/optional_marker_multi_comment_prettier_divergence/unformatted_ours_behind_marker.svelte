<script lang="ts">
	// two line comments ahead of the optional marker each keep a line of their own,
	// and a comment behind the marker goes ahead of it
	type A = {
		[K in keyof T] // c1
			? // c2
			: V;
	};
	type B = {
		[K in keyof T] // c3
			? /* c4 */ : V;
	};
</script>
