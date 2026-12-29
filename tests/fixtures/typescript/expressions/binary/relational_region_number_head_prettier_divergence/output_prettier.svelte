<script lang="ts">
	// Behind a `>` that may close a type-argument region, a `(` commits the list: `(1).d` there
	// makes `fn(a < b, c > (1).d)` the generic call `a<b, c>(1).d`. So a number that heads a
	// chain prints bare, and an integer takes a point of its own ahead of the `.`.

	// Call and `new` arguments, array elements, a sequence and a template.
	fn(a < b, c > (1).d);
	new Fn(a < b, c > (1).d());
	const a1 = [a < b, c > (1).toFixed()];
	(a < b, c > (0).toString());
	const a2 = `${(a < b, c > (1).d)}`;

	// Every other number is complete ahead of the `.`.
	fn(a < b, c > (1.5).d);
	fn(a < b, c > (1.0).d);
	fn(a < b, c > (0.5).d);
	fn(a < b, c > (1e3).d);
	fn(a < b, c > (0x1f).d);
	fn(a < b, c > (0b1).d);
	fn(a < b, c > 1n.d);
	fn(a < b, c > (1_000).d);

	// Behind any other token than a `.` an integer needs no point.
	fn(a < b, c > 1!.d);
	fn(a < b, c > 1!());
	fn(a < b, c > (1)?.d);
	fn(a < b, c > (1)[0]);
	fn(a < b, c > 1![0].d);

	// Leading a longer operand, whose own pair is left out with it.
	fn(a < b, c > (1).d + e);
	fn(a < b, c > ((1).d % e) + f);
	fn(a < b, c > (1).d ? e : f);
	fn(a < b, y, c > (1).d);
	fn(a < b < c, d >> ((1).e * f));

	// A comment between the two.
	fn(a < b, c > (1) /* k */.d);

	// Behind a region no list can be read from, each authoring keeps its own.
	const b1 = a < b && c > (1).d;
	const b2 = a < b && c > (1).d;

	// Everywhere else the number takes the pair.
	fn(a, c > (1).d);
	fn(g(a < b), c > (1).d);
	fn(a < b, c >> (1).d);
	fn(a < b, (1).d);
	fn(a < b, c > d + (1).e);
</script>

<!-- A template expression takes the same rule. -->
{fn(a < b, c > (1).toFixed())}
