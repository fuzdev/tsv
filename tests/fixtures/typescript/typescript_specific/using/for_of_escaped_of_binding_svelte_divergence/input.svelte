<script>
	// a using declaration binding `of` in a for-of head keeps the name escaped: bare,
	// `using of of` is the for-of over the identifier `using`
	for (using o\u{66} of y);
	for (using o\u{66} of of);
	for await (using o\u{66} of of);
	// an `await using` head has no such reading, so its binding prints decoded
	for (await using of of y);
</script>
