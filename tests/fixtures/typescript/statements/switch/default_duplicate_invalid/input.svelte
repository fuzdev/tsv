<script lang="ts">
	// `CaseBlock` holds at most one `DefaultClause` (acorn "Multiple default
	// clauses", tsc TS1113). The count is per switch: a nested switch has its own.
	switch (a) {
		case 1:
			b();
			break;
		default:
			switch (c) {
				default:
					d();
			}
	}

	switch (e) {
		default:
		case 2:
			f();
	}
</script>
