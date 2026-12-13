<script lang="ts">
	// A reserved word in an IdentifierName position (a key, a member, a method, an enum
	// member, an export alias) is a name, so its escaped spelling reads as the same name
	let a, x, y;
	x = { if: 1, this: 2 };
	x = a.if;
	x = a?.this;
	class C {
		this() {}
	}
	enum E {
		if
	}
	export { a as if };

	// A contextual keyword where it reads as an identifier: the escaped spelling names
	// the same identifier
	x = async(y);
	x = of;
	x = any;
	x = { get };

	// `this` as a parameter and in a type query, and a type keyword heading a qualified name
	function fn(this: A) {}
	type B = typeof this;
	let z: any.C;

	// A contextual keyword as a binding or a parameter name, and a reserved word as a
	// module export or import name
	let from = 1;
	function g(as: A) {}
	let any = 1;
	x = undefined;
	export { if } from './a';
	import { if as k } from './a';
</script>
