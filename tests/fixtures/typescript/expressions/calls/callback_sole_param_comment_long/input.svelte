<script lang="ts">
	// A single-line block comment inside the sole parameter's object type rides in the type like a
	// member. Holding a nested object type: at 100 the broken-out argument line holds the object
	// type flat
	fn(
		lead,
		(a: { b: { c: C; /* c */ e: E }; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) => {
			g(a);
		}
	);

	// At 101 the object type breaks for width there, its nested type flat, in both formatters
	fn(
		lead,
		(a: {
			b: { c: C; /* c */ e: E };
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) => {
			g(a);
		}
	);

	// A `function` with an object return type: at 100 the hug fits up to the return type's `{`,
	// so the return type breaks
	fn(lead, function (a: { b: C; /* c */ d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }): {
		r: R;
	} {
		g(a);
	});

	// At 101 it does not, so the arguments break out, the return type broken inside
	fn(
		lead,
		function (a: { b: C; /* c */ d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }): {
			r: R;
		} {
			g(a);
		}
	);

	// A comment between the return type's `:` and its `{`: at 100 the hug fits up to the `{`
	fn(lead, function (a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }): /* c */ {
		r: R;
	} {
		g(a);
	});

	// At 101 it does not
	fn(
		lead,
		function (a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }): /* c */ {
			r: R;
		} {
			g(a);
		}
	);

	// Under `new` a multi-line block between the return type's `:` and its `{` rides along too:
	// both formatters hug, the object type broken for width
	new Fn(lead, function (a: {
		b: C;
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}): /* k
	k */ { r: R } {
		g(a);
	});
</script>
