<script lang="ts">
	// a test call whose argument carries a comment is no test call: it keeps the author's
	// blank line and breaks its arguments out, as an ordinary call does
	it(
		'name' /* c */,

		() => {
			g();
		}
	);

	// an ordinary call keeps the author's blank line and breaks its arguments out
	foo(
		'name' /* c */,

		() => {
			g();
		}
	);
</script>
