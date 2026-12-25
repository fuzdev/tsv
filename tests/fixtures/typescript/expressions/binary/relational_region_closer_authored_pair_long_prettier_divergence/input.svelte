<script lang="ts">
	function* g() {
		// At 100 columns a paired `yield` operand stays on one line
		fn(
			a < b,
			yield (cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc > (lower + upper) / 2)
		);
		// At 101 columns the comparison hangs inside the pair, as a bare one hangs in a pair of its own
		fn(
			a < b,
			yield (
				ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc > (lower + upper) / 2
			)
		);
	}
</script>

<!-- At 100 columns the pair and the list stay on one line -->
{fn(a < b, (c > (d, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee)) && f)}

<!-- At 101 columns the list breaks, one element a line, and the pair stays -->
{fn(
	a < b,
	(c > (d, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee)) && f
)}

<!-- An element too wide for a line breaks behind the pair -->
{fn(
	a < b,
	(cccccccccccccccccccccccccccccccccccccccccccccccccc > (d, e)) &&
		ffffffffffffffffffffffffffffffffffffffffffffffffff
)}

<!-- A paired comparison too wide for a line breaks inside its pair, ahead of the `>` -->
{fn(
	a < b,
	(cccccccccccccccccccccccccccccccccccccccccccccccccc
		> (d, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee)) && f
)}

<!-- A paired arrow at 100 columns stays on one line -->
{useMemo(lo < hi, ((v) => pick(v, limitttttttttttttttttttttttttttttttttttt > (lower + upper) / 2)))}

<!-- At 101 columns its body breaks inside the pair, whose `)` closes with the call's -->
{useMemo(lo < hi, ((v) =>
	pick(v, limittttttttttttttttttttttttttttttttttttt > (lower + upper) / 2)
))}

<!-- A paired arrow around an object keeps the pair when the object breaks -->
{fn(a < b, (() => ({
	kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: c > (d, e),
	ffffffffffffffffffffffffffffff
})))}
