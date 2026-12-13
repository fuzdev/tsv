<script lang="ts">
	// A reserved word in an IdentifierName position (a key, a member, a method, an enum
	// member, an export alias) is a name, so its escaped spelling reads as the same name
	let a, x, y;
	x = { \u0069f: 1, th\u0069s: 2 };
	x = a.\u0069f;
	x = a?.th\u{69}s;
	class C {
		th\u0069s() {}
	}
	enum E {
		\u0069f
	}
	export { a as \u0069f };

	// A contextual keyword where it reads as an identifier: the escaped spelling names
	// the same identifier
	x = \u0061sync(y);
	x = \u006ff;
	x = \u0061ny;
	x = { \u0067et };

	// `this` as a parameter and in a type query, and a type keyword heading a qualified name
	function fn(\u0074his: A) {}
	type B = typeof \u0074his;
	let z: \u0061ny.C;

	// A contextual keyword as a binding or a parameter name, and a reserved word as a
	// module export or import name
	let fr\u006fm = 1;
	function g(\u0061s: A) {}
	let \u0061ny = 1;
	x = \u0075ndefined;
	export { \u0069f } from './a';
	import { \u0069f as k } from './a';
</script>
