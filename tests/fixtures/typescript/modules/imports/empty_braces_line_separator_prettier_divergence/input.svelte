<script lang="ts">
	// empty braces holding a line break alone
	import {} from 'a';
	import type {} from 'b';

	// a comment inside them
	import {} from // c1
		'c';
	import {} from /* c2 */ 'd';
</script>
