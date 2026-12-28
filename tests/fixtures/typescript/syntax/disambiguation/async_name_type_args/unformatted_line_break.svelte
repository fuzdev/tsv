<script lang="ts">
	// Call with type arguments
	async
		<A>(b);
	async
		<A, B>(c, d);
	async
		<A<B>>(c);
	async
		<A[]>();

	// A comment ahead of the list
	async/* c */ <A>(b);

	// Chains behind the call
	async
		<A>(b)(c);
	async
		<A>(b).c;
	async
		<A>(b)[c];

	// Tagged template
	async
		<A>`b`;

	// Instantiation
	const s1 = async
		<A>;
	const s2 = async
		<A, B>;

	// An arrow function as the argument
	async
		<A>((b) => c);
	async<A>(async <T, U>(b: T) => c);

	// An assignment as the argument, spelled like a parameter default
	async
		<A>((b = 1));

	// Ahead of an arrow function in the next statement
	async
		<A>(b);
	(c) => d;

	// In a conditional
	const s3 = a ? async
		<A>(b) : c;
	const s4 = a ? b : async
		<A>(c);

	// As an argument
	fn(async
		<A>(b), c);
	fn(async
		<A, B>(c));

	// A heritage clause, class members and a constructor
	class C extends async<A> {
		a = async
		<A>(b);
		async<T>(b: T) {}
	}
	new async<A>(b);

	// An object's method and value
	const o = { async<T>(b: T) {}, a: async<A>(b) };

	// Iterated
	for (const b of async
		<A>(c)) {
	}
</script>

{async<A>(b)}
<div data-attr={async<A>(b)}></div>
