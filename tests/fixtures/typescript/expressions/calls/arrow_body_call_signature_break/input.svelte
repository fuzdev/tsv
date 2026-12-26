<script lang="ts">
	// A callback whose parameters hold a line break, the lone argument of a call that is an arrow
	// function's body
	run(() =>
		fn(
			(a: {
				b: {
					c: C;
				};
				d: E;
			}) => {
				g(a);
			}
		)
	);
	run(() =>
		fn(
			(
				a: {
					b: C;
				},
				d: E
			) => {
				g(a);
			}
		)
	);
	run(() =>
		fn(
			(
				a, // c
				b
			) => {
				g(a);
			}
		)
	);
	run(() =>
		fn(
			(
				a = {
					b: 1
				}
			) => {
				g(a);
			}
		)
	);
	run(() =>
		fn(
			(
				a, // c
				b
			) => ({
				k: a
			})
		)
	);
	run(() =>
		fn(
			(
				a, // c
				b
			) => {}
		)
	);
	// A `function`
	run(() =>
		fn(
			function (
				a, // c
				b
			) {
				g(a);
			}
		)
	);
	// The arrow function whose body the call is
	run(x, () =>
		fn(
			(
				a, // c
				b
			) => {
				g(a);
			}
		)
	);
	new Run(() =>
		fn(
			(
				a, // c
				b
			) => {
				g(a);
			}
		)
	);
	o.run(async () =>
		fn<T>(
			(
				a, // c
				b
			) => {
				g(a);
			}
		)
	);
</script>
