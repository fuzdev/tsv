<script lang="ts">
	// a union member's stripped pair, one comment inside it and one behind it
	type A =
		| B // c1
		// c2
		| C;

	// a later member's
	type D =
		| E
		| F // c3
		// c4
		| G;

	// a function type's kept pair
	type H =
		| ((a: 1) => void) // c5
		// c6
		| I;

	// the break alone behind the pair
	type J =
		| K // c7
		| L;

	// a nested conditional in a true branch
	type M = N extends O
		? P extends Q
			? 1
			: 2 // c8
		: 3;
</script>
