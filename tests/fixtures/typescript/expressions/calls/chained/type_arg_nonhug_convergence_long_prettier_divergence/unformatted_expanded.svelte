<script lang="ts">
	// Declarator: an array of a type literal that fits on no line of the expanded chain, while the
	// first line up to the `<` fits, so the chain stays flat and the `<…>` breaks around the
	// literal, broken too
	const rows1 = db
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// A reference whose sole argument is the literal: the same
	const rows2 = db
		.where(filter)
		.select<
			Partial<{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}>
		>(columns);

	// A second type argument: the same
	const rows3 = db
		.where(filter)
		.select<
			Key,
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}
		>(columns);

	// The first of two type arguments: the same
	const rows4 = db
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			},
			Key
		>(columns);

	// A tuple: the same
	const rows5 = db
		.where(filter)
		.select<
			[
				{
					id: string;
					name: string;
					email: string;
					kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
				}
			]
		>(columns);

	// An intersection: the same
	const rows6 = db
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			} & Base
		>(columns);

	// An array of a mapped type: the same
	const rows7 = db
		.where(filter)
		.select<
			{
				[K in Keys]:
					string | number | boolean | Kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk;
			}[]
		>(columns);

	// No arguments, under `await`: the same
	const rows8 = await db
		.from(table)
		.select(columns)
		.eq(key, id)
		.returns<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>();

	// Call argument: the same
	send(
		db
			.where(filter)
			.select<
				{
					id: string;
					name: string;
					email: string;
					kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
				}[]
			>(columns)
	);

	// Property value: the same
	const result = {
		rows: db
			.where(filter)
			.select<
				{
					id: string;
					name: string;
					email: string;
					kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
				}[]
			>(columns)
	};

	// Return value under `await`: the same
	async function load() {
		return await db
			.where(filter)
			.select<
				{
					id: string;
					name: string;
					email: string;
					kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
				}[]
			>(columns);
	}

	// An optional link: the same
	const rows9 = db
		?.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// A non-null link: the same
	const rows10 = db!
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// A `new` head: the same
	const rows11 = new Db(a)
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// A short head that merges into the chain's first line: the same
	const rows12 = db
		.prepare(query)
		.all<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// A last call taking a block-bodied callback: the same
	const rows13 = db
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>((row) => {
			return row.name;
		});

	// A statement: the same
	query
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// A last call taking an expression-bodied callback: the same
	const rows23 = db
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>((row) => row.id);

	// A `this` head: the same
	const rows24 = this.db
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// A computed link: the same
	const rows25 = db[key]
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// A `readonly` array: the same
	const rows26 = db
		.where(filter)
		.select<
			readonly {
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// An argument in redundant parens (the parens only the unformatted_ours variant keeps): the same
	const rows32 = db
		.where(filter)
		.select<
			Key,
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// Lower boundary: the literal fits flat on its own line inside the expanded chain's broken
	// `<…>` (exactly 100), so the chain breaks and the literal stays flat
	const rows14 = db
		.where(filter)
		.select<
			{ id: string; name: string; email: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date }[]
		>(columns);

	// One char wider (101): the chain stays flat and the literal breaks
	const rows15 = db
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// A second type argument, at 100: the chain breaks
	const rows16 = db
		.where(filter)
		.select<
			Key,
			{ id: string; name: string; email: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date }
		>(columns);

	// One char wider (101): the chain stays flat
	const rows17 = db
		.where(filter)
		.select<
			Key,
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}
		>(columns);

	// The first type argument's line ends at its comma: at 100 the chain breaks
	const rows18 = db
		.where(filter)
		.select<
			{ id: string; name: string; email: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date },
			Key
		>(columns);

	// One char wider (101): the chain stays flat
	const rows19 = db
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			},
			Key
		>(columns);

	// An intersection with two members after the literal breaks again after the second, so the
	// literal's line ends at that `&`: exactly 100 there, so the chain breaks
	const rows29 = db
		.where(filter)
		.select<
			{ id: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: number } & Alpha &
				Beta
		>(columns);

	// One char wider (101): the chain stays flat
	const rows33 = db
		.where(filter)
		.select<
			{
				id: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: number;
			} & Alpha &
				Beta
		>(columns);

	// An intersection with one member after the literal: the line ends at that member, exactly
	// 100, so the chain breaks
	const rows34 = db
		.where(filter)
		.select<
			{ id: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: number } & Base
		>(columns);

	// With a type argument after the intersection, the line still ends at the `&` (no comma):
	// exactly 100, so the chain breaks
	const rows35 = db
		.where(filter)
		.select<
			{ id: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: number } & Alpha &
				Beta,
			Key
		>(columns);

	// No arguments: the literal's own line ends at its `[]`, exactly 100, so the chain breaks
	const rows30 = db
		.from(table)
		.where(filter)
		.select<
			{ id: string; name: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date }[]
		>();

	// Upper boundary: the first line up to the `<` is exactly 100, so the chain stays flat
	const rows20 = db
		.where(filter)
		.sssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// One char wider (101): the first line does not fit, so the chain breaks with the literal
	// broken inside its `<…>`
	const rows21 = db
		.where(filter)
		.ssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssssss<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// control: an earlier call takes a function argument, so the chain breaks with the literal
	// broken in both formatters
	const rows22 = db
		.where((row) => row.active)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns);

	// control: a record holds the literal one list deeper, after its key; where the literal fits
	// flat there, the chain breaks in both formatters
	const rows27 = db
		.where(filter)
		.select<
			Record<
				string,
				{ id: string; name: string; email: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date }
			>
		>(columns);

	// control: a tuple of the literal and another element breaks around both; where the literal
	// fits flat on its own line inside it, the chain breaks in both formatters
	const rows28 = db
		.where(filter)
		.select<
			[
				{ id: string; name: string; email: string; kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date },
				B
			]
		>(columns);

	// control: an empty type literal has nothing to break, so the chain breaks in both formatters
	const rows31 = await database
		.where(filterExpressionValue)
		.select<{}[]>(columnsListValue, anotherArgument, yetAnotherArgumentX);

	// control: a short head merged into a statement prints the chain on one line, the `<…>`
	// broken around the literal, in both formatters
	db.where(filter).select<
		{
			id: string;
			name: string;
			email: string;
			kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
		}[]
	>(columns);
</script>

<!-- Template expression position: the same -->
<p>
	{db
		.where(filter)
		.select<
			{
				id: string;
				name: string;
				email: string;
				kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk: Date;
			}[]
		>(columns)}
</p>
