<script lang="ts">
	// a callback: the `{` line holds the comment at 100, and the hug holds it
	fnNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNN(lead, (a: { /* c1 */
		aaaa: A;
	}) => {
		g(a);
	});

	// at 101 the comment takes the line past the print width, so the arguments break out
	fnNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNN(
		lead,
		(a: { /* c2 */
			aaaa: A;
		}) => {
			g(a);
		}
	);

	// an alias: the `{` line holds the comment at 100
	type TNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNN = { /* c3 */
		aaaa: A;
	};

	// at 101 the alias breaks after `=`
	type TNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNN =
		{ /* c4 */
			aaaa: A;
		};
</script>
