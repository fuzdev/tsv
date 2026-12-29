<script>
	// The body's first operand takes a pair: the comment stays inside it, on the header's line
	if (a)
		/* c */ (b, d);
	if (a)
		/* c */ (b && d) || e;
	if (a) b;
	else
		/* c */ (d % e) * f;
</script>
