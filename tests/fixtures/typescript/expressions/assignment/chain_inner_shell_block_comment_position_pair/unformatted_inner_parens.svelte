<script lang="ts">
	// A block comment in the shell of an assignment chain's innermost value stays inside the
	// pair the position adds around the whole chain, where the same comment written in that
	// pair stays: that `)` survives, so the comment would have to cross it to reach the `;`
	const k = y = (a = c /* c */);
	const g = () => y = (a = c /* c */);
	function h() {
		return y = (a = c /* c */);
	}

	// where no pair closes over the chain, the comment follows the `;` as a bare value's does
	x = y = (a = c /* c */);
</script>
