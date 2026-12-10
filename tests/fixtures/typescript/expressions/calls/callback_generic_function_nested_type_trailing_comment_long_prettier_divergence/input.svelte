<script lang="ts">
	// A comment trailing the line of a member holding a nested type counts toward that line: at 100
	// the hug holds it, at 101 the arguments break out
	fn(lead, function <T>(a: {
		b: { c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC; e: E }; /* c */
		d: D;
	}) {
		g(a);
	});

	fn(
		lead,
		function <T>(a: {
			b: {
				c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC;
				e: E;
			}; /* c */
			d: D;
		}) {
			g(a);
		}
	);
</script>
