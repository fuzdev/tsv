<script lang="ts">
	// a generic `function`: the member holding a nested type fits on its hug line at 100, the
	// `{`-line comment not counted toward it — the hug holds
	fn(lead, function <
		T
	>(a: { /* c1 */ b: { c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC; e: E }; d: D }) {
		g(a);
	});

	// at 101 the hug would break the nested type, so the arguments break out
	fn(
		lead,
		function <T>(a: {
			/* c2 */
			b: {
				c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC;
				e: E;
			};
			d: D;
		}) {
			g(a);
		}
	);

	// an arrow: the same boundary
	fn(
		lead,
		(a: {
			/* c3 */
			b: {
				c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC;
				e: E;
			};
			d: D;
		}) => {
			g(a);
		}
	);

	fn(
		lead,
		(a: {
			/* c4 */
			b: {
				c: CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC;
				e: E;
			};
			d: D;
		}) => {
			g(a);
		}
	);
</script>
