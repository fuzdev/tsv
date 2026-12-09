<script lang="ts">
	// At 100 the signature fits flat on the call's line, so the callback hugs flat
	fn(function <T>(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {
		g(a);
	});

	// At 101 it does not: the argument breaks out, the signature flat on the broken-out line
	fn(
		function <T>(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {
			g(a);
		}
	);

	// a signature too wide for the broken-out line breaks its parameters there
	fn(
		function <T>(
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		) {
			g(a);
		}
	);

	// no parameters: the type parameter list alone
	fn(
		function <T extends Record<string, Ccccccccccccccccccccccccccccccccccccccccccccccccccccccc>>() {
			g(a);
		}
	);

	// control: a parameter with a type annotation, both formatters hug and break the parameters
	fn(function <T>(
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
	) {
		g(a);
	});

	// control: without type parameters, both formatters break the argument out
	fn(
		function (
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		) {
			g(a);
		}
	);
</script>
