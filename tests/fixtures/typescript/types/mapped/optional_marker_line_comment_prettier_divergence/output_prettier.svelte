<script lang="ts">
	// a line comment ahead of the optional marker drops the marker to its own line
	type A = {
		[
			K in keyof T // c1
		]?: /* c2 */ V;
	};
</script>
