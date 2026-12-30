<script lang="ts">
	// tsc reads a `{}` directly behind `extends` as the class body, so the pair stays
	class A extends ({}).b {}

	class B extends ({}).b() {}

	class C extends ({})[b] {}

	const d = class extends ({}).b {};

	// a non-empty object is read as the heritage
	class E extends { a: 1 }.a {}
</script>
