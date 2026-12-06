<script lang="ts">
	// A comma is a type-argument separator, so a `>` in a later sibling closes the region an
	// earlier sibling's `<` opened, and a `(` past that `>` commits the list on any line. The
	// clarity pair both formatters put around an instantiation operand is that `(` here:
	// `fn(a < b, c > (f<T>))` is the generic call `a<b, c>(f<T>)`. So the operand prints bare.
	fn(a < b, c > (f<T>));
	new Fn(a < b, c > (f<T>));
	const a1 = [a < b, c > (f<T>), d];

	// The instantiation may stand under a prefix operator or an `await`.
	fn(a < b, c > (!f<T>));
	fn(a < b, c > (typeof f<T>));
	fn(a < b, c > (await f<T>));

	// The token past the comparison decides the comparison's own pair: a follower that does not
	// join the instantiation's `>` leaves it bare, one that does keeps it.
	fn(a < b, c > (f<T>) == d);
	fn(a < b, c > (f<T>) && d);
	fn(a < b, c > (f<T>) ? d : e);
	fn(a < b, c > (f<T>) >= d);
	fn(a < b, c > (f<T>) < d);
	fn(a < b, c > (await f<T>) >= d);

	// The rule is keyed on which regions are open, so it reaches a comparison no list can be
	// read from as well.
	const b1 = a < b && c > (f<T>);

	// A `>` no region reaches keeps the pair.
	const b2 = c > (f<T>);
	const b3 = c > (f<T>) >= d;
</script>

<!-- A template expression takes the same rule. -->
{fn(a < b, c > (f<T>))}
