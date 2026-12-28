<script lang="ts">
	// The last case holds a lone `;`, which is not printed, and a comment on its line trails
	// the label
	switch (a1) {
		case 1: ; // c1
	}
	switch (a1) {
		case 1: ; /* c1 */
	}
	switch (a1) {
		case 1: ; /* c1 */ // c2
	}
	switch (a1) {
		default: ; // c1
	}
	switch (a1) {
		case 0:
		case 1: ; // c1
	}

	// A comment below it keeps its own line
	switch (a2) {
		case 1: ; // c1
		// c2
	}
	switch (a2) {
		case 1: ; // c1

		// c2
	}

	// On its own line above the `;`
	switch (a3) {
		case 1:
		// c1
		;
	}

	// Another case follows: the comment trails the label all the same
	switch (a4) {
		case 1: ; // c1
		case 2:
			b();
	}
	switch (a4) {
		case 1: ; /* c1 */
		case 2:
			b();
	}
	switch (a4) {
		case 1: ; /* c1 */ // c2
		case 2:
			b();
	}
	switch (a4) {
		default: ; // c1
		case 2:
			b();
	}

	// and what is below it keeps its place
	switch (a5) {
		case 1: ; // c1

		case 2:
			b();
	}
	switch (a5) {
		case 1: ; // c1
		// c2
		case 2:
			b();
	}

	// A `;` on its own line, and more than one
	switch (a6) {
		case 1:
			; // c1
		case 2:
			;
			; // c2
	}
	switch (a6) {
		default: ; /* c1 */ ;
	}

	// Behind a case with a body
	switch (a7) {
		case 1:
			b();
			break;
		default: ; // c1
	}

	// A comment on the next label's line leads that label
	switch (a8) {
		case 1: ; /* c1 */ case 2:
			b();
	}

	// A block ahead of the `;`, on the `;` line below the label, keeps that line
	switch (a9) {
		case 1:
			/* c1 */ ; // c2
	}

	// The last case of a switch nested in a case, and of one that ends a function
	function f() {
		switch (a10) {
			case 1:
				switch (b) {
					default: ; // c1
				}
			default: ; // c2
		}
	}
</script>
