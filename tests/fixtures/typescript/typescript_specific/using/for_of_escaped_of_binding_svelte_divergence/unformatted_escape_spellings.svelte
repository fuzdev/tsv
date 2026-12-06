<script>
	// a using declaration binding `of` in a for-of head keeps the name escaped: bare,
	// `using of of` is the for-of over the identifier `using`
	for (using \u{6f}f of y);
	for (using o\u0066 of of);
	for await (using \u006ff of of);
	// an `await using` head has no such reading, so its binding prints decoded
	for (await using of of y);
</script>
