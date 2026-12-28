<script lang="ts">
	// A generic function type as the return type, with a default behind type arguments
	const fn1 = (a: A): (<T extends B<C> = D>(b: T) => T) => a;

	// Behind type parameters
	const fn2 = <U extends A>(a: U): (<T extends B<C> = D>(b: T) => T) => a;

	// Async arrow
	const fn3 = async (a: A): (<T extends B<C> = D>(b: T) => T) => a;

	// Async generic arrow
	const fn4 = async <U extends A>(a: U): (<T extends B<C> = D>(b: T) => T) => a;

	// In a conditional's consequent
	const s1 = a ? (b: A): (<T extends B<C> = D>(c: T) => T) => b : c;

	// As a type argument
	const fn5 = (a: A): Promise<<T extends B<C> = D>(b: T) => T> => a;
	const fn6 = async <U extends A>(a: U): Promise<<T extends B<C> = D>(b: T) => T> => a;

	// As a second type argument
	const fn7 = (a: A): E<F, <T extends B<C> = D>(b: T) => T> => a;

	// A construct type as a type argument
	const fn8 = (a: A): E<new <T extends B<C> = D>(b: T) => T> => a;

	// Behind another type parameter, bare and with a default
	const fn9 = (a: A): E<<T, U extends B<C> = D>(b: T) => U> => a;
	const fn10 = (a: A): E<<T = A, U extends B<C> = D>(b: T) => U> => a;

	// Behind another type parameter whose default is more than a name
	const fn11 = (a: A): E<<T, U = B.C, V extends B<C> = D>(b: T) => V> => a;
	const fn12 = async <W extends A>(a: W): E<<T, U = B.C, V extends B<C> = D>(b: T) => V> => a;
	const fn13 = async <W extends A>(a: W): E<F, <T, U = B[], V extends B<C> = D>(b: T) => V> => a;
</script>
