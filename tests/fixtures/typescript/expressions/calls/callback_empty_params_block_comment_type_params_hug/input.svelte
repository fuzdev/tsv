<script lang="ts">
	// A hugged arrow whose type-parameter list breaks breaks its empty parameter list open
	// around the comment too, as the list does when the hug breaks at its `(`
	foo('ddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd', <
		TTTTTTTTTTTTTT,
		UUUUUUUUUUUUUU
	>(
		/* c */
	) => {
		a();
	});
</script>
