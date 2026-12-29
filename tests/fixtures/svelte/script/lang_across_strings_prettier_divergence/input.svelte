<script>
	let { a, b, c, fn, attrs } = $props();
	const tag = '<script ' + attrs + ' lang=\'ts\'>';
</script>

{fn(a < b, c > (a, b))}
{tag}
