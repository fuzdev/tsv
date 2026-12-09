<script lang="ts">
	// A destructuring `LexicalBinding` / `VariableDeclaration` takes an `Initializer`
	// (tsc TS1182). A for-in/of head binds without one, and an ambient declaration
	// (`declare`, or anything inside a `declare` namespace, module or global) has none.
	const { a } = b;
	let [c] = d,
		{ e } = f;
	var { g }: H = i;

	for (const { j } of k) {
	}
	for (let [l] in m) {
	}
	for (const { n } = o; ;) {
		break;
	}

	declare const { p }: Q;
	declare let [r]: S;
	declare namespace T {
		const { u }: V;
	}
	declare global {
		var { w }: X;
	}
	declare module 'y' {
		export const [z]: A;
	}
</script>
