<script lang="ts">
	// A sole type argument that is one object-like type united only with `null` / `void`
	// keeps its `<>` hugged when the member must break: the member breaks inside, the
	// outer `<` and `>` stay on the member's first and last lines.

	// an object type in the member's type arguments
	const a = fn<(Array<{
		b: string;
	}> | null)>(null);

	// the members in any order, `void` like `null`
	const c = fn<(null | Array<{
		b: string;
	}>)>(null);
	const d = fn<Promise<{
		b: string;
	}> | void>(null);

	// a member whose type arguments break one per line, or nest
	const e = fn<Map<
		string,
		{
			b: string;
		}
	> | null>(null);
	const f = fn<Array<
		Array<{
			b: string;
		}>
	> | null>(null);

	// a line comment or a multi-line block comment inside the member
	const g = fn<Array<{
		b: string; // c
	}> | null>(null);
	const h = fn<Array<
		// c
		string
	> | null>(null);
	const i = fn<Array</* c1
	c2 */ string> | null>(null);

	// a block comment after the union, and a directive inside the member
	const j = fn<Array<{
		b: string;
	}> | null /* c */>(null);
	const k = fn<Array<{
		// prettier-ignore
		b:   string;
	}> | null>(null);
</script>
