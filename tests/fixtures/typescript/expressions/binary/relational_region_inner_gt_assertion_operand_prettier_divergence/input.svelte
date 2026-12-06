<script lang="ts">
	// an angle-bracket assertion behind a `>` that may close a type-argument region prints its `<`
	// directly behind that `>`, a token acorn-typescript lets follow a list — so the comparison
	// keeps a pair of its own, whose `(` stands where no `>` precedes it
	fn(a < b, (c > <U>x));
	fn(a < b, (c > <U>x) == d);
	fn(a < b, (c > <U>x + d));
	fn(a < b, (c > <U>x.y));
	fn(a < b, (c > <U>f<T>) && d);
	fn(a < b, (c > <U>f<T>), d);
	fn(a < b, (c > <U>x) ? d : e);

	// the rule's cost: "may close" is the parser's superset, so the pair stands where no parser
	// reads a list (`b && c` is no type)
	x = a < b && (c > <U>x);

	// controls: no region open, a pair the tree owes, an operator that closes no region
	fn(a, c > <U>x);
	fn(a < b, (c > <U>x) + d);
	fn(a < b, c >= <U>x);
</script>
