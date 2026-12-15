<script lang="ts">
	// A rest parameter outside a class method with a body: tsc's checker reports TS1206
	// for each decorator, as for any other parameter here
	function fn1(@dec ...a) {}

	const fn2 = function (@dec ...b: T[]) {};

	const obj = { fn3(@dec ...c) {} };

	declare function fn4(@dec ...d: T[]): void;

	function fn5(@dec ...e: T[]): void;
	function fn5() {}

	abstract class A {
		fn6(@dec ...f: T[]): void;
		fn6() {}

		abstract fn7(@dec1 @dec2 ...g: T[]): void;
	}

	// A decorator argument that breaks forces the callback's parameter list open
	foo(
		x,
		function (
			@dec(() => {
				return 1;
			})
			...i
		) {}
	);

	// An optional rest (TS1047, also deferred) keeps its `?`
	class B {
		fn8(@dec ...h?: T[]) {}
	}
</script>
