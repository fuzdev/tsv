<script lang="ts">
	// A for-of iterable is an AssignmentExpression, so a comma sequence there is the
	// iterable only inside parens; bare, the comma is a syntax error (see input_invalid_*).
	// A for-in object is a full Expression: its bare sequence parses, printed in parens.
	for (const x of (a, b)) {
		void x;
	}

	for (x of (a, b)) {
		void x;
	}

	async function f() {
		for await (const x of (a, b)) {
			void x;
		}
	}

	for (const k in (a, b)) {
		void k;
	}
</script>
