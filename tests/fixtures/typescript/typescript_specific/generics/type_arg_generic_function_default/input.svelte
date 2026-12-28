<script lang="ts">
	// A generic function type as the type argument, with a default behind type arguments
	fn1<<T extends A<B> = C>(a: T) => T>(b);

	// A construct type
	fn2<new <T extends A<B> = C>(a: T) => T>(b);

	// An abstract construct type
	fn3<abstract new <T extends A<B> = C>(a: T) => T>(b);

	// As the second type argument
	fn4<A, <T extends A<B> = C>(a: T) => T>(b);

	// As a type argument's own type argument
	fn5<D<<T extends A<B> = C>(a: T) => T>>(b);

	// Behind another type parameter, bare and with a default
	fn6<<T, U extends A<B> = C>(a: T) => U>(b);
	fn7<<T = A, U extends A<B> = C>(a: T) => U>(b);

	// Behind another type parameter whose default is more than a name
	fn8<<T, U = A.B, V extends A<B> = C>(a: T) => V>(b);
	fn9<A, <T, U = A.B, V extends A<B> = C>(a: T) => V>(b);
	fn10<A, <T, U = A[], V extends A<B> = C>(a: T) => V>(b);
	fn11<A, <T, U = A<B, C>, V extends A<B> = C>(a: T) => V>(b);
	fn12<A, <T, U = A | B, V extends A<B> = C>(a: T) => V>(b);
	fn13<A, <T, U = { a: A }, V extends A<B> = C>(a: T) => V>(b);
	fn14<A, <T, U = (a: A, b: B) => C, V extends A<B> = C>(a: T) => V>(b);

	// A shift whose right operand is a comparison
	const s1 = a << b >= c;
</script>
