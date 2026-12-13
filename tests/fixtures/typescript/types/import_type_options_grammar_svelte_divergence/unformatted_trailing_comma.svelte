<script lang="ts">
	// An import type's options are tsc's import-attributes object: one `with` (or `assert`)
	// key whose value is an object of attributes
	type A = import('./a', { with: { type: 'json', }, });
	type B = import('./b', { assert: { type: 'json' }, });
	type C = typeof import('./c', { with: { type: 'json', } });
	type D = import('./d', { with: { 'resolution-mode': 'import' }, }).E<F>;
	type G = import('./g', { with: {}, });
	type H = import('./h', { with: { if: 'a', }, });
</script>
