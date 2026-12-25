<script lang="ts">
	// A `>>` closes the two regions a `<<` opens, a `>>>` three
	fn(a << b, (c >> (d, e)));
	fn(a << b, (c >> (d, e)) || f);
	fn(a << b, (c >> `t`) && d);
	const a1 = [a << b, (c >> (d, e))];
	fn(a < b << c, (d >>> (e, f)));
	fn(a < b << c, (d >>> (e, f)) == g);
</script>
