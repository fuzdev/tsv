<script lang="ts">
	// The hugged body ends the curried chain, so an arrow inside it is none of the chain's
	const a =
		(x: T): H =>
		(y) => ({ b: (z) => z, c: f((z) => g(z)) });

	// Destructured head
	const b =
		({ x }) =>
		(y) => ({
			b: (z) => z,
			c: [({ z }) => z]
		});

	// Array body
	const c =
		(x: T): H =>
		(y) => [(z) => z, f((z) => g(z))];

	// A curried arrow inside it starts a chain of its own
	const d =
		(x: T): H =>
		(y) => ({
			b:
				(z: T): H =>
				(w) =>
					z,
			c: (z) => (w) => z
		});

	// Template body
	const e =
		(x: T): H =>
		(y) =>
			`${f((z) => g(z))}`;

	// Comment in the body's gap
	const g =
		(x: T): H =>
		(y) => /* c */ ({ b: (z) => z });
</script>
