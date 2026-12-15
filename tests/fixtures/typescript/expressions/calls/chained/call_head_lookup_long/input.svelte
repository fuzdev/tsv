<script lang="ts">
	// a lookup after a call head opens the second group: the call alone is the chain head
	// 100 chars - stays inline
	const a = fn().p.c().d('zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz');
	// 101 chars - breaks after the head call
	const b = fn()
		.p.c()
		.d('zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz');
	// 100 chars - stays inline
	const c = fn()[key].c().d('zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz');
	// 101 chars - breaks after the head call
	const d = fn()
		[key].c()
		.d('zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz');

	// past two calls with a function argument the chain breaks at any width
	const e = fn()
		[key].filter((x) => x)
		.map((x) => x);
	const f = fn(a)
		.p.filter((x) => x)
		.map((x) => x);
	const g = fn()
		['s'].filter((x) => x)
		.map((x) => x);
	const h = fn()
		?.p.filter((x) => x)
		.map((x) => x);
	const i = fn<T>()
		.p.filter((x) => x)
		.map((x) => x);
	const j = fn()()
		.p.filter((x) => x)
		.map((x) => x);
	const k = fn()!
		.p.filter((x) => x)
		.map((x) => x);
	const l = fn!()
		.p.filter((x) => x)
		.map((x) => x);
	const y = fn!!()
		.p.filter((x) => x)
		.map((x) => x);
	const u = fn?.()
		.p.filter((x) => x)
		.map((x) => x);
	const v = fn()
		.p.q.filter((x) => x)
		.map((x) => x);
	const w = fn()[0]
		.p.filter((x) => x)
		.map((x) => x);

	// controls: the head is no call, or the lookup is a numeric index
	const m = a
		.fn()
		[key].filter((x) => x)
		.map((x) => x);
	const n = Object.values(a)
		[key].filter((x) => x)
		.map((x) => x);
	const o = fn()[0]
		.filter((x) => x)
		.map((x) => x);
	const q = new A()[key].filter((x) => x).map((x) => x);
	const r = (await fn())[key].filter((x) => x).map((x) => x);

	class B {
		#p = 0;
		m() {
			// a private member after a call head; a member callee on `this` is a control
			fn()
				.#p.filter((x) => x)
				.map((x) => x);
			return this.fn()
				[key].filter((x) => x)
				.map((x) => x);
		}
	}

	// positions
	fn()
		[key].filter((x) => x)
		.map((x) => x);
	function fn1() {
		return fn()
			[key].filter((x) => x)
			.map((x) => x);
	}
	fn2(
		fn()
			[key].filter((x) => x)
			.map((x) => x)
	);
	const s = () =>
		fn()
			[key].filter((x) => x)
			.map((x) => x);
	const t = {
		p: fn()
			[key].filter((x) => x)
			.map((x) => x)
	};
</script>

{fn()
	[key].filter((x) => x)
	.map((x) => x)}
