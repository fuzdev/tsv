<script lang="ts">
	// A multi-line block on its own line above a specifier keeps the specifier on the line
	// below it
	import {
		a1,
		/**
		 * c
		 */
		b1
	} from './a';

	// Above the first specifier, and above a lone one
	import {
		/**
		 * c
		 */
		a2,
		b2
	} from './a';
	import {
		/**
		 * c
		 */
		a3
	} from './a';

	// A default binding, a rename and an inline type
	import d4, {
		/**
		 * c
		 */
		a4 as b4,
		/**
		 * c
		 */
		type c4
	} from './a';

	// A plain block, whose lines keep their own indentation
	import {
		a5,
		/* c1
		c2 */
		b5
	} from './a';

	// Glued to the specifier, the block stays on its line
	import {
		a6,
		/**
		 * c
		 */ b6
	} from './a';

	// Below the last specifier
	import {
		a7,
		b7
		/**
		 * c
		 */
	} from './a';

	// A multi-line block inside a specifier opens the braces too, so a block above that
	// specifier keeps its line
	import {
		/* c1 */
		a8 /* c2
		c3 */ as b8,
		c8
	} from './a';

	// Exports take the same rule
	export {
		a1,
		/**
		 * c
		 */
		b1
	};
	export {
		/**
		 * c
		 */
		a2 as c2,
		b2
	} from './b';
	export {
		a3
		/**
		 * c
		 */
	};
</script>
