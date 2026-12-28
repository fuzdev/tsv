<script lang="ts">
	// a comment behind the `:`, between two `;` that are not printed, trails the label
	switch (a1) {
		case 1: ; /* c */ ;
	}
	switch (a1) {
		case 1: ; /* c */ ;
		case 2:
			b();
	}

	// a comment ahead of the only `;` and one behind it
	switch (a2) {
		case 1: /* c1 */ ; /* c2 */
	}

	// a line comment ends its line, so the next one takes its own
	switch (a3) {
		case 1:
			; // c1
			; // c2
	}
	switch (a3) {
		case 1:
			; // c1
			; // c2
		case 2:
			b();
	}

	// `default` keeps the comment behind the `:` in both formatters
	switch (a4) {
		default: ; /* c */ ;
	}

	// a block between two `;` and a line comment behind the second
	switch (a5) {
		case 1: ; /* c1 */ ; // c2
	}

	// a comment on its own line ahead of the `;` stays the first of the two
	switch (a6) {
		case 1:
			// c1
			; // c2
	}
	switch (a6) {
		case 1:
			/* c1 */
			; /* c2 */
		case 2:
			b();
	}

	// a block ahead of the only `;`, with the next label on its line
	switch (a7) {
		case 1: /* c */ ; case 2:
			b();
	}

	// a block behind a line comment's `;` stays behind it
	switch (a8) {
		case 1: // c1
			; /* c2 */
	}

	// a blank line between two comments stays, ahead of the last `;`
	switch (a9) {
		case 1: ; // c1

			// c2
			;
		case 2:
			b();
	}
	switch (a9) {
		case 1: ; /* c1 */

			/* c2 */
			;
		case 2:
			b();
	}
</script>
