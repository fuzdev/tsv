<script lang="ts">
	class A extends B {
		fn1() {
			// a `super` head keeps its first member on its line, as a `this` head does
			const a = super
				.fn()
				.then((x) => x.c())
				.then((y) => y.d)
				.catch((e) => fn2(e));
			super
				.fn()
				.then((x) => x.c())
				.then((y) => y.d)
				.catch((e) => fn2(e));
			a = super
				.fn()
				.then((x) => x.c())
				.then((y) => y.d)
				.catch((e) => fn2(e));
			fn3(
				fn4(
					super
						.fn()
						.then((x) => x.c())
						.then((y) => y.d)
						.catch((e) => fn2(e))
				)
			);
			const o = {
				a: super
					.fn()
					.then((x) => x.c())
					.then((y) => y.d)
					.catch((e) => fn2(e))
			};
			// a computed `super` lookup, the production's other form, answers the same way
			const b = super
				[k]()
				.then((x) => x)
				.catch((e) => e)
				.finally(() => 1);
			// the `this` head, merged by both formatters
			this.fn()
				.then((x) => x.c())
				.then((y) => y.d)
				.catch((e) => fn2(e));
			// a short `super` chain stays on one line in both
			super.fn().then((x) => x.c());
			return super
				.fn()
				.then((x) => x.c())
				.then((y) => y.d)
				.catch((e) => fn2(e));
		}
	}
</script>
