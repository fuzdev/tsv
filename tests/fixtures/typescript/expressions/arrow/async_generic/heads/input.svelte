<script lang="ts">
	// Two type parameters
	const fn1 = async <T, U>(a: T) => a;

	// Constraints
	const fn2 = async <T extends A>(a: T) => a;
	const fn3 = async <T extends A<B>, U extends { a: T }>(a: T) => a;
	const fn4 = async <T extends (a: A) => B>(a: T) => a;
	const fn5 = async <T extends (A extends B ? C : D)>(a: T) => a;

	// Defaults
	const fn6 = async <T extends A = B>(a: T) => a;
	const fn7 = async <T, U = A<T>>(a: T) => a;
	const fn8 = async <T, U = <V, W = A>(b: V) => W>(a: T) => a;
	const fn9 = async <T, U = A<<V, W = B>(b: V) => W>>(a: T) => a;

	// `const` type parameter
	const fn10 = async <const T extends A>(a: T) => a;

	// Contextual keywords as names
	const fn11 = async <type, async>(a: type) => a;
	const fn12 = async <string, out>(a: string) => a;

	// Return types
	const fn13 = async <T, U>(a: T): Promise<U> => a;
	const fn14 = async <T, U>(a: T): Promise<{ a: U }> => a;
	const fn15 = async <T extends A>(a: A): a is T => a;
	const fn16 = async <T extends A>(a: A): asserts a is T => a;

	// Return types named as a type's keywords are
	const fn17 = async <T, U>(a: T): is<U[]> => a;
	const fn18 = async <T, U>(a: T): abstract<A | B> => a;
	const fn19 = async <T, U>(a: T): A.new<U[]> => a;
	const fn20 = async <T, U>(a: T): a is is<U[]> => a;

	// Parameters
	const fn21 = async <T, U>() => a;
	const fn22 = async <T, U>({ a }: T, [b]: U, ...c: A[]) => a;
	const fn23 = async <T, U>(a = b < c, d = e > f) => a;

	// Nested in a parameter's default and in a body
	const fn24 = async <T, U>(a = async <V, W>(b: V) => b) => a;
	const fn25 =
		async <T, U>(a: T) =>
		async <V, W>(b: V) =>
			b;

	// A comparison's right operand follows the body
	const fn26 = async <T, U>(a: T) => a < b;

	// A comment ahead of the arrow
	const fn27 = async <T, U>(a: T) /* => */ => a;

	// As an argument, behind a comparison
	fn(a < b, async <T, U>(c: T) => c);

	// In a class field and a property
	class A {
		a = async <T, U>(b: T) => b;
	}
	const o = { a: async <T, U>(b: T) => b };
</script>
