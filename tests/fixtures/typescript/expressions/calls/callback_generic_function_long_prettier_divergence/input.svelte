<script lang="ts">
	// At 100 the signature fits flat on the call's line, so the callback hugs flat
	fn(lead, function <T>(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Ttttttttttttttttttttttttttttttttttttttttt) {
		g(a);
	});

	// At 101 it does not: the arguments break out, the signature flat on the broken-out line
	fn(
		lead,
		function <T>(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Tttttttttttttttttttttttttttttttttttttttttt) {
			g(a);
		}
	);

	// two parameters
	fn(
		lead,
		function <T>(
			aaaaaaaaaaaaaaaaaaaaaaaaaaa: Tttttttttttttttttttttt,
			bbbbbbbbbbbbbbbbbbbbbbbb: Bbbbbbbbbbbbbbbbbbbbb
		) {
			g(a);
		}
	);

	// a return type
	fn(
		lead,
		function <T>(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Tttttttttttttttttttttttttttttttttttttt): void {
			g(a);
		}
	);

	// async
	fn(
		lead,
		async function <T>(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Tttttttttttttttttttttttttttttttttttttt) {
			await g(a);
		}
	);

	// two type parameters
	fn(
		lead,
		function <T, U>(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Tttttttttttttttttttttttttttttt) {
			g(a);
		}
	);

	// a signature too wide for the broken-out line breaks its parameters there
	fn(
		lead,
		function <T>(
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Ttttttttttttttttttttttttttttttttttttttttt
		) {
			g(a);
		}
	);

	// in a member chain
	obj
		.a()
		.fn(
			lead,
			function <T>(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Ttttttttttttttttttttttttttttttttt) {
				g(a);
			}
		);

	// A sole parameter's object type: at 100 the broken-out line holds it flat, so the arguments
	// break out
	fn(
		lead,
		function <T>(a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) {
			g(a);
		}
	);

	// At 101 it does not, so the callback keeps the hug with the object type broken
	fn(lead, function <T>(a: {
		b: C;
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	});

	// An authored expansion of a short object type keeps the hug as written
	fn(lead, function <T>(a: {
		b: C;
	}) {
		g(a);
	});

	// An authored expansion of an object type holding a nested object type keeps the hug, where
	// the same callback without type parameters breaks the arguments out
	fn(lead, function <T>(a: {
		b: { c: C; e: E };
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	});

	// control: without type parameters, both formatters break the arguments out
	fn(
		lead,
		function (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Tttttttttttttttttttttttttttttttttttttttttt) {
			g(a);
		}
	);

	// control: as the first argument, both formatters hug and break the parameters
	fn(function <T>(
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa: Tttttttttttttttttttttttttttttttttttttttt
	) {
		g(a);
	}, lead);
</script>
