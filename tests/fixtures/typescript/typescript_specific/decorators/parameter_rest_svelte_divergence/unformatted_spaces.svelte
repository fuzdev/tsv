<script lang="ts">
	class A {
		// A rest parameter takes parameter decorators as every other parameter does
		fn1(  @dec   ...  a) {}

		// Multiple decorators, with an annotation
		fn2(@dec1   @dec2   ...b :  number[]) {}

		// Member and call decorators, after another parameter
		fn3( x ,  @a.b.c   ...c ) {}
		fn4(x, @dec(1) ...d: T[]) {}

		// Destructuring arguments
		fn5(  @dec   ...  [e, f]) {}
		fn6(  @dec   ...  { g }) {}

		// Other method kinds
		static fn7(  @dec   ...  h) {}
		async *fn8(  @dec   ...  i) {}
		[key](  @dec   ...  j) {}
		#fn9(  @dec   ...  k) {}

		// A line break after the decorator breaks the list
		fn10(
			@dec
			...l
		) {}

		// Constructor, beside a parameter property
		constructor(
			private m: number,
			@Inject( TOKEN )   ...n: T[]
		) {}
	}
</script>
