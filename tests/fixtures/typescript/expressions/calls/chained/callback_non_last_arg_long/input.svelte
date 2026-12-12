<script lang="ts">
	// The callback is a MIDDLE argument; its flat signature line fits at exactly 100
	obj.a().b(
		lead,
		function (a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) {
			return a;
		},
		tail
	);

	// At 101 the arguments still break out, and the chain stays on one line
	obj.a().b(
		lead,
		function (a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) {
			return a;
		},
		tail
	);

	// Before a trailing spread
	obj.a().b(
		lead,
		function (a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) {
			return a;
		},
		...rest
	);

	// An arrow callback
	obj.a().b(
		lead,
		(a: { b: C; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }) => {
			return a;
		},
		tail
	);

	// A `new` holding the callback, as a chain call's argument
	obj.a().b(
		lead2,
		new Fn(lead, function (a: {
			b: C;
			d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
		}) {
			return a;
		})
	);
</script>
