<script lang="ts">
	// a stripped `)` alone on its line is no blank line between two calls: the chain stays on
	// one line
	(
		a.b()
	)
		.c().d();
	const e = (
		a.b()
	)
		.c().d();

	// CONTROL: a blank the author did write
	(
		a.b()
	)

		.c().d();
</script>
