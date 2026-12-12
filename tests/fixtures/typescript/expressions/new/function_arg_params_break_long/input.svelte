<script lang="ts">
	// Under `new` a function's parameters stay breakable in the hug; the signature fits at exactly 100
	new Fn(lead, function (a: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE, z: Z) {
		return a;
	});

	// At 101 the hug holds and the parameters break inside it
	new Fn(lead, function (
		a: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE,
		z: Z
	) {
		return a;
	});

	// An object type among several parameters
	new Fn(lead, function (
		a: { b: { c: C; e: E }; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE },
		z: Z
	) {
		return a;
	});

	// A `this` parameter
	new Fn(lead, function (
		this: T,
		a: { b: { c: C; e: E }; d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE }
	) {
		return a;
	});

	// A sole parameter's object type, too wide for the call's line
	new Fn(lead, function (a: {
		b: C;
		d: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE;
	}) {
		return a;
	});

	// Control: a plain call flattens the parameters, so its arguments break out instead
	fn(
		lead,
		function (a: EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE, z: Z) {
			return a;
		}
	);
</script>
