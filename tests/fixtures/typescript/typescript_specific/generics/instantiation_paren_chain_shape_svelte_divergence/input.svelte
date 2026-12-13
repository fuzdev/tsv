<script lang="ts">
	// an instantiation parenthesized as a `new` callee stays the callee
	new (a<b>)();
	new (a.b<c>)();
	new ((a?.b)!<c>)();
	// an optional chain ends before a bare instantiation, which wraps it
	a?.b<c>;
	new (a?.b<c>)();
	(a?.b<c>)``;
	(a?.b<c>)[0];
</script>
