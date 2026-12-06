<script lang="ts">
	// Own-line comments with no blank between them in the `}`→`else` gap keep their
	// lines and stay together
	if (a) {
		f();
	}
	// c1
	// c2
	else {
		g();
	}

	// Block comments
	if (a) {
		f();
	}
	/* c3 */
	/* c4 */
	else {
		g();
	}

	// A longer run
	if (a) {
		f();
	}
	// c5
	// c6
	// c7
	else {
		g();
	}

	// else-if is the same gap
	if (a) {
		f();
	}
	// c8
	// c9
	else if (b) {
		g();
	}

	// A non-block consequent reaches this gap through its own terminator
	if (a) f();
	// c10
	// c11
	else g();

	// A block run in that terminator gap
	if (a) f();
	/* c12 */
	/* c13 */
	/* c14 */
	/* c15 */
	else g();
</script>
