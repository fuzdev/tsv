<script lang="ts">
	// a bare comma sequence as the `export =` value: tsc reads an AssignmentExpression and
	// rejects the comma, acorn-typescript reads a full Expression, which
	// `expected_svelte.json` records
	export = a, b;
</script>
