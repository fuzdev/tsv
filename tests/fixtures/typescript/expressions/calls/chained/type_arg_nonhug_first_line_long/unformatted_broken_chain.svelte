<script lang="ts">
	// An array of a type literal the author expanded: at 100 the chain's first line up to the `<`
	// fits, so the chain stays flat
	const rows1 = db
		.where(filter)
		.ssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			{
				id: string;
				name: string;
			}[]
		>(columns);

	// One char wider (101): the chain breaks
	const rows2 = db
		.where(filter)
		.sssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			{
				id: string;
				name: string;
			}[]
		>(columns);

	// A second type argument: at 100 the chain stays flat
	const rows3 = db
		.where(filter)
		.ssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			Key,
			{
				id: string;
				name: string;
			}
		>(columns);

	// One char wider (101): the chain breaks
	const rows4 = db
		.where(filter)
		.sssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			Key,
			{
				id: string;
				name: string;
			}
		>(columns);

	// A reference holding the literal: at 100 the chain stays flat
	const rows5 = db
		.where(filter)
		.ssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			Partial<{
				id: string;
				name: string;
			}>
		>(columns);

	// One char wider (101): the chain breaks
	const rows6 = db
		.where(filter)
		.sssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			Partial<{
				id: string;
				name: string;
			}>
		>(columns);

	// A record of a type literal: at 100 the chain stays flat
	const rows7 = db
		.where(filter)
		.ssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			Record<
				string,
				{
					id: string;
					name: string;
				}
			>
		>(columns);

	// One char wider (101): the chain breaks
	const rows8 = db
		.where(filter)
		.sssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			Record<
				string,
				{
					id: string;
					name: string;
				}
			>
		>(columns);

	// A type literal in a union: at 100 the chain stays flat
	const rows9 = db
		.where(filter)
		.ssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			| {
					id: string;
					name: string;
			  }
			| undefined
		>(columns);

	// One char wider (101): the chain breaks
	const rows10 = db
		.where(filter)
		.sssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			| {
					id: string;
					name: string;
			  }
			| undefined
		>(columns);

	// An intersection the literal leads: at 100 the chain stays flat
	const rows11 = db
		.where(filter)
		.sssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			{
				id: string;
				name: string;
			} & Base
		>(columns);

	// One char wider (101): the chain breaks
	const rows12 = db
		.where(filter)
		.ssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			{
				id: string;
				name: string;
			} & Base
		>(columns);
</script>
