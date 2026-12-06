<script lang="ts">
	// an instantiation operand of a binary operator keeps a pair, through a prefix operator
	// or an angle-bracket assertion printed bare around it
	a = (-f<T>) * 2;
	a = x == (-f<T>);
	a = (typeof f<T>) == 'function';
	a = x + (<U>f<T>);
	a = (await f<T>) * 2;
	a = x ** (f<T>);
	a = (f<T>) ** 2;
	a = x / (f<T>);
	a = (f<T>) <= x;
	a = x >> (f<T>);
	// the right operand of `instanceof` / `in` stays bare when it is the instantiation itself
	a = x instanceof f<T>;
	a = x in f<T>;
	a = x instanceof (-f<T>);
	a = x in (<U>f<T>);
	// a logical operator takes no pair
	a = f<T> && x;
	a = x ?? f<T>;
	// a superclass keeps its pair, apart from the heritage's own list
	class A extends (f<T>) {}
	class B extends f<T> {}
</script>

{(-f<T>) * 2}
{x instanceof f<T>}
{new (Foo<T>)()}
{new (a.b<T>)(x)}
