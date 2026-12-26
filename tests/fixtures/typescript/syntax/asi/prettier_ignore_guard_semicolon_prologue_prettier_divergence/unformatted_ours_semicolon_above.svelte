<script lang="ts">
	// a `;` ahead of a string keeps it out of the directive prologue; without the `;` the string
	// needs parentheses to stay out, so a `prettier-ignore` above it freezes nothing
	;
	// prettier-ignore
	'use   strict';
	fn(a);

	// a function body has a prologue of its own
	function f1() {
		;
		// prettier-ignore
		'use   strict';
		fn(a);
	}
	const f2 = () => {
		;
		// prettier-ignore
		"use   strict";
	};

	// behind a directive the prologue is still open
	function f3() {
		'use strict';
		;
		// prettier-ignore
		'use   asm';
		fn(a);
	}

	// a directive trailing the string freezes nothing either
	function f4() {
		;
		'use   strict'; // prettier-ignore
		fn(a);
	}

	// a callback whose return type breaks
	fn(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, function (): Promise<{
		a: number;
		b: string;
		c: ccccccccccccccccccccccccccccccccccccccc;
	}> {
		;
		// prettier-ignore
		'use   strict'
	});
</script>
