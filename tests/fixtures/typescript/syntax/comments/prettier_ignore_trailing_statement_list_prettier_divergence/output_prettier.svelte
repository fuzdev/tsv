<script lang="ts">
	// every statement list: the last statement before the `}` and one before it
	function f() {
		fn1( a ); // prettier-ignore
		fn2(a);
		return  { x:  1 }; // prettier-ignore
	}
	const g = () => {
		throw  a; // prettier-ignore
	};
	const obj = {
		m() {
			fn1( a ); // prettier-ignore
		}
	};
	{
		fn1( a ); // prettier-ignore
		fn2( a ); /* prettier-ignore */
	}
	if (cond) {
		fn1( a ); /* prettier-ignore */
	}
	class A {
		static {
			fn1( a ); // prettier-ignore
			fn2(a);
		}
		m() {
			fn1( a ); // prettier-ignore
		}
	}
	namespace B {
		fn1( a ); // prettier-ignore
		fn2(a);
	}
	declare module 'c' {
		const a : 1; // prettier-ignore
		const b: 2;
	}
	switch (a) {
		case 1:
			fn1( a ); // prettier-ignore
			fn2(a);
		default: {
			fn1( a ); // prettier-ignore
		}
	}
	for (;;) {
		break; // prettier-ignore
	}
	export default function  h( a ) {  }; // prettier-ignore
	@dec( a )
	export class D  { x = 1 }; // prettier-ignore
</script>
