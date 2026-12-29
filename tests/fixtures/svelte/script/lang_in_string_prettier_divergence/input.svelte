<script>
	let { a, b, c, fn } = $props();
	const tag = '<script lang=\'ts\'>';
	const other = "kept";
</script>

{fn(a < b, c > (a, b))}
{tag}
