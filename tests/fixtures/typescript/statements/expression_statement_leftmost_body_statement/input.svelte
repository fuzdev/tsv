<script lang="ts">
	// the pair around the node that starts the statement survives a statement in that node's body
	(function () {
		a;
	}).call(this);
	(async function () {
		a;
	}).call(this);
	(function* b() {
		a;
	})().next();
	(function () {
		a;
	}).c;
	(function () {
		a;
	})[0]();
	(function () {
		a;
	})?.c();
	(function () {
		a;
	})!.c();
	(function () {
		a;
	}).c = 1;
	(function b() {
		a;
	}) + 1;
	(function b() {
		a;
	}) as T;
	(class {
		m() {
			a;
		}
	}).name;
	(class {
		static {
			a;
		}
	}).b();
	(
		@dec
		class {
			m() {
				a;
			}
		}
	).name;
	({
		m() {
			a;
		}
	}).m();
	({
		m: function () {
			a;
		}
	}).m();

	// and one in a parameter default, a computed key, a field or a template
	(function (
		b = () => {
			a;
		}
	) {}).call(this);
	({
		[(() => {
			a;
		})()]: 1
	}).c;
	(class {
		[(() => {
			a;
		})()] = 1;
	}).name;
	(class {
		b = () => {
			a;
		};
	}).name;
	({
		b: `${() => {
			a;
		}}`
	}).b;

	// nested
	(function () {
		(class {
			m() {
				a;
				({
					m() {
						a;
					}
				}).m();
			}
		}).name;
		(function () {
			a;
		}).call(this);
	}).call(this);

	// in a chain that breaks, with a statement in its arguments too
	(function () {
		a;
	})
		.b(() => {
			a;
		})
		.c(() => {
			a;
		})
		.d();

	// as another statement's body
	if (b)
		(function () {
			a;
		}).call(this);
	else
		(class {
			m() {
				a;
			}
		}).name;
	for (;;)
		({
			m() {
				a;
			}
		}).m();
	while (b)
		(function () {
			a;
		}).call(this);
	c: (function () {
		a;
	}).call(this);

	// inside a function body
	const d = () => {
		(function () {
			a;
		}).call(this);
		a;
	};
	class E {
		m() {
			({
				m() {
					a;
				}
			}).m();
		}
	}
</script>

<button
	onclick={() => {
		(function () {
			a;
		}).call(this);
	}}
>
	b
</button>
