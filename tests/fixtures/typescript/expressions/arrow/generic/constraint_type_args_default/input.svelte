<script lang="ts">
	// The constraint's type-argument close, then the default's `=`
	const fn1 = <T extends A<B> = C>(a: T) => a;

	// Nested type arguments
	const fn2 = <T extends A<B<C>> = D>(a: T) => a;

	// A second type parameter
	const fn3 = <T, U extends A<T> = B>(a: T, b: U) => a;

	// A default that ends in type arguments, ahead of the list's own close
	const fn4 = <T extends A<B> = C<D>>(a: T) => a;

	// A function type constraint, whose `=>` closes nothing
	const fn5 = <T extends (a: A) => B<C> = D>(a: T) => a;

	// A generic function type constraint, with a default in its own list
	const fn6 = <T extends <U extends A<B> = C>(a: U) => U>(a: T) => a;

	// An annotated generic arrow in a conditional's consequent
	const s1 = a ? <T extends A<B> = C>(b: T): D => b : e;

	// A `>=` that is the comparison
	const s2 = a < b >= c;

	// A `>=` past a type assertion
	const s3 = <A<B>>a >= b;

	// Async generic arrow
	const fn7 = async <T extends A<B> = C>(a: T) => a;
</script>
