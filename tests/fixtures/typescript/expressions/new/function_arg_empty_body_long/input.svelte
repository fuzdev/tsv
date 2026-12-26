<script lang="ts">
	// A `function` with an empty body, last of several `new` arguments, leaves what holds the
	// `new` on one line
	f1(new X1('s', function () {}));
	const v1 = [new X1('s', function () {}), 1];
	const v2 = { k: new X1('s', function () {}) };
	const v3 = () => new X1('s', function () {});
	const v4 = a ? new X1('s', function () {}) : b;
	const v5 = a || new X1('s', function () {});
	if (new X1('s', function () {})) b;
	f1(new X1('s', function () {}).c().d());
	f1(new X1('s', new X2('t', function () {})));

	// Named, async and generator functions, with parameters and a return type
	f2(new X2('s', function g() {}));
	f2(new X2('s', async function* (a, { b }, c = 1) {}));
	f2(new X2('s', function (a: A, b: { c: C }): B {}));

	// The one-line form at exactly 100
	f3(new X3('s', function (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {}));

	// At 101 the outer call breaks
	f3(
		new X3('s', function (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {})
	);

	// The `new` on its own line at exactly 100
	f3(
		new X3('s', function (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) {})
	);

	// At 101 the parameters break inside the hug
	f3(
		new X3('s', function (
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
			bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
		) {})
	);

	// Under an angle-bracket cast the pair around the whole `new` opens first
	const v6 = <T>(
		new X('s', function (
			aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
			bbbbbbbbbbbbbbbbbbbbbbbbbb
		) {})
	);
	// A body that breaks keeps the cast attached
	const v7 = <T>new X('s', function (
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
		bbbbbbbbbbbbbbbbbbbbbbbbbb
	) {
		c();
	});
</script>

<p title={new X1('s', function () {})}>a</p>
{#if new X1('s', function () {})}b{/if}
{f1(new X1('s', function () {}))}
