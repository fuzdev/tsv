<script>
	fn(a < b, c > (d, e));
	fn(a < b, () => c, d > (e || f));
	fn(a < ((b) => c), d > (e, f));
	fn(a < (b | c), d > (e, f));
	[a < b, c > (d, e)];
	const x = { a: a < b, b: fn(a < b, c > (d, e)) };
</script>
