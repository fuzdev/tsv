<script>
	// A block comment ending the comma's line stays there when the list breaks, and the next
	// specifier goes below
	import {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc
	} from './a';
	import {
		a1 /* c1 */
		, /* c2 */
		b1, // c3
		c1
	} from './b';

	// Exports take the same rule
	export {
		aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
		, /* c */
		bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
		cccccccccccccccccccccccccccccc
	};

	// Import attributes, where the author's blank line below the comment is kept
	import d from './c' with {
		type: 'json'
		, /* c */
		attr: 'value'
	};
	import e from './d' with {
		type: 'json', /* c */

		attr: 'value'
	};
	import f from './e' with {
		type: 'json', /* c1 */

		attr: 'value' // c2
	};
</script>
