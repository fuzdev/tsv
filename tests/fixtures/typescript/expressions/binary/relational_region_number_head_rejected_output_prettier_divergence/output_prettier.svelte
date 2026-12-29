<script lang="ts">
	// To tsc a `<<` opens type parameters, and a `(` that opens an element behind it is a
	// parameter list with no name in it: tsc rejects `fn(a << (1).d, e > (f, g))`. So a number
	// that heads a chain there prints bare, as one behind the `>` does.

	// The right operand of the `<<`, alone and ahead of another element.
	fn(a << (1).d, e > (f, g));
	fn(a << 1!.d, e > (f, g));
	fn(a << (1.5).d, k << l, e > (f, g));
	fn(a < b, c << (1).d, e > (f, g));

	// The elements behind it, the one that holds the `>` included.
	fn(a << b, (1).d, e > (f, g));
	fn(a << b, 1!.d, h[d], e > (f, g));
	fn(a << b, k, (1).d, e > (f, g));
	fn(a << b, (1).d > (f, g));

	// Behind the `>` of an assertion.
	fn(a < b, <T>(1).d, e > (f, g));

	// Behind the `>` or the `>>` itself.
	fn(a << b, c.d > (1).d);
	fn(a << b, c >> (1).d);
	fn(a << b, c >> ((1).d * 2));
	fn(a < b, (c > (1).d) as T);
	fn(a < b, [c > (1).d]);
	fn(a < b, c > (0).toFixed());
</script>
