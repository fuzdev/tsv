<script lang="ts">
	// Two block comments in a gap whose comments Prettier moves ahead of the keyword join the
	// operand's line behind it, the second one on a line of its own too
	const a = b as
	/* c1 */
	/* c2 */
	A;
	const c = d satisfies
	/* c1 */
	/* c2 */
	B;

	type C = D extends
	/* c1 */
	/* c2 */
	E ? 1 : 2;
	type F<G extends
	/* c1 */
	/* c2 */
	H, I =
	/* c1 */
	/* c2 */
	J> = 1;
	function fn(k): k is
	/* c1 */
	/* c2 */
	K {}
	type L = [m:
	/* c1 */
	/* c2 */
	M];

	class N extends
	/* c1 */
	/* c2 */
	O {}
	class P implements
	/* c1 */
	/* c2 */
	Q {}
	interface R extends
	/* c1 */
	/* c2 */
	S {}

	import t from
	/* c1 */
	/* c2 */
	'./t';
</script>
