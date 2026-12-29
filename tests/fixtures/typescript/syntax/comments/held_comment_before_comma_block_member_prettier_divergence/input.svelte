<script lang="ts">
	// A comment floated past a sequence's pair, with a member behind it: the item may end on the comment
	const a = [
		(c, d).e, // c1
		/* c2 */ f
	];
	const b = [
		(c, d)?.e, // c1
		/* c2 */ f
	];
</script>
