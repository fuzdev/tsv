<script lang="ts">
	// A decorator's own call never takes the composition layout, with or without a `!`
	@dec(mods.find((m) => m), 'd')
	class A {}

	@dec(mods.find((m) => m)!, 'd')
	class B {}

	class C {
		@dec(mods.find((m) => m), 'd')
		method() {}

		@dec(mods.find((m) => m)!, 'd')
		other() {}

		@dec(mods.find((m) => m), 'd')
		prop = 1;

		@dec(mods.find((m) => m)!, 'd')
		other_prop = 1;

		constructor(@dec(mods.find((m) => m)!, 'd') param: P) {}
	}

	@registry.dec(mods.find((m) => m)!, 'd')
	class D {}

	@(registry.get().dec(mods.find((m) => m)!, 'd'))
	class E {}

	@(new Dec(mods.find((m) => m), 'd' /* deep */))
	class F {}

	@(new Dec(mods.find((m) => m), 'd'))
	class G {}

	// A call nested inside the decorator's expression still composes
	@dec(
		outer(
			mods.find((m) => m),
			'd'
		)
	)
	class H {}

	@(dec(a)(mods.find((m) => m), 'd'))
	class I {}
</script>
