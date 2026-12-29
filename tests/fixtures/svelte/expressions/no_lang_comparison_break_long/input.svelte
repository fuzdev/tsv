<script>
	let { a, b, fn } = $props();
</script>

<!-- 100 -->
{fn(
	a < b,
	'cccccccccccccccccccccccccccccccccccccccccccccc' > 'ddddddddddddddddddddddddddddddddddddddddddddd'
)}

<!-- 101 -->
{fn(
	a < b,
	'cccccccccccccccccccccccccccccccccccccccccccccc' >
		'dddddddddddddddddddddddddddddddddddddddddddddd'
)}
