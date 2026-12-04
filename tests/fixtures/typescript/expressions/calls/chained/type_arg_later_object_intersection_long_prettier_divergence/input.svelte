<script lang="ts">
	// An intersection with an object type after its first member, as the sole type argument:
	// the chain breaks and the later object type breaks for width
	const rows1 = db
		.where(filter)
		.select<
			{ id: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date } & {
				x: 1;
			}
		>(columns);

	// The same intersection inside a reference
	const rows2 = db
		.where(filter)
		.select<
			Promise<
				{ id: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date } & {
					x: 1;
				}
			>
		>(columns);

	// The same intersection as a function type's parameter
	const rows3 = db
		.where(filter)
		.select<
			(
				a: { id: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date } & {
					x: 1;
				}
			) => void
		>(columns);

	// A later member that holds an object type: prettier glues it to the `&` the same way
	const rows4 = db
		.where(filter)
		.select<
			{ id: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date } & Partial<{
				x: 1;
			}>
		>(columns);
</script>
