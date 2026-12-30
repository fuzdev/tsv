<script lang="ts">
	// tsc ends a bare `new import.meta` at its `.`, so the pair stays
	new (import.meta)();

	new (import.meta.A)();

	new (import.meta.a.B)(b);

	new (import.meta[0])();

	const a = new (import.meta.A)().b;

	new (import.meta.A!)();

	// a pair the callee already prints needs no second one
	new (import.meta.a())();

	new (import.meta as any)();

	// `new.target` needs none
	function f() {
		new new.target();
		new new.target.A();
	}
</script>
