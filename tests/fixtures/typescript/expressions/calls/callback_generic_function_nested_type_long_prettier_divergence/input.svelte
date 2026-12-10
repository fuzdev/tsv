<script lang="ts">
	// A sole parameter's object type holding a nested object type: at 100 the broken-out line holds
	// it flat, so the arguments break out
	fn(
		lead,
		function <T>(a: { b: { c: C; e: E }; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) {
			g(a);
		}
	);

	// At 101 it does not, so the callback keeps the hug with the object type broken and its nested
	// type flat
	fn(lead, function <T>(a: {
		b: { c: C; e: E };
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	});

	// in a member chain, which stays flat
	obj.a().fn(lead, function <T>(a: {
		b: { c: C; e: E };
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	});

	// The hug holds the line of the member holding the nested type: at 100 it fits there
	fn(lead, function <T>(a: {
		b: { c: C; e: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE };
		d: E;
	}) {
		g(a);
	});

	// At 101 it does not, so the hug would break the nested type: every argument breaks out, the
	// nested type broken inside the broken-out argument
	fn(
		lead,
		function <T>(a: {
			b: {
				c: C;
				e: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
			};
			d: E;
		}) {
			g(a);
		}
	);

	// control: under `new` both formatters keep the hug and break the object type
	new Fn(lead, function <T>(a: {
		b: { c: C; e: E };
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		g(a);
	});

	// control: under `new`, where the hug cannot hold the nested member's line either, both
	// formatters keep the hug with the nested type broken
	new Fn(lead, function <T>(a: {
		b: {
			c: C;
			e: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		};
		d: E;
	}) {
		g(a);
	});

	// control: without type parameters, both formatters break every argument out
	fn(
		lead,
		function (a: {
			b: { c: C; e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) {
			g(a);
		}
	);
</script>
