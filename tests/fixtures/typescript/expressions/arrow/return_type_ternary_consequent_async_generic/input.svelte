<script lang="ts">
	// `async<A>(b) : c => d` in a consequent is a call and the ternary's `:` — no second
	// `:` follows the would-be arrow
	const s1 = a ? async<A>(b) : (c) => d;

	// Without an argument
	const s2 = a ? async<A>() : (b) => c;

	// Two type arguments
	const s3 = a ? async<A, B>(b, c) : (d) => e;

	// A second `:` keeps the return type
	const s4 = a ? async <T, U>(b): c => d : e;

	// The arrow function's body is a call and the ternary's `:`
	const s5 = a ? async <T, U>(b) => c(d) : (e) => f;

	// Without a return type
	const s6 = a ? async <T, U>(b) => c : d;

	// Outside a consequent the `:` is a return type
	const fn1 = async <T, U>(b): c => d;
</script>
